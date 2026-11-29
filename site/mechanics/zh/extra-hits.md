> 出处：WF模拟（WFSim）机制参考 | 原文：https://wfsim.app/mechanics/zh/extra-hits | 更新：2026-11-29 | English：https://wfsim.app/mechanics/extra-hits | 引用说明：https://wfsim.app/reuse

# 【Warframe｜星际战甲】额外打击段（Extra Hits）与隐藏物理面板全解析

> **整理与署名**：WFSim（WF模拟）｜[wfsim.app](https://wfsim.app)  
> **范围**：Warframe 额外打击段（Extra Hit）的统一结算公式、歧视三吃阶梯、异常基底与元素双吃法则、**真理密语**的武器化结算与爆炸引爆联动，以及**剧毒鞭笞**在投射物武器与投掷近战上的“隐藏物理面板错位”完整机制。

---

## 核心公式速查

* **额外打击段直伤**：
  $$\text{额外段伤害} = \text{触发段伤害} \times \text{额外段比例} \times \text{括号修正} \times \text{二次部位倍率} \times F$$
  * $F = 1 + \text{歧视加成}$；触发段自身已吃过 1 次 $F$，因此额外段直伤天然携带 **$F^2$**。
  * **二次部位倍率**：仅 **真理密语（Xata's Whisper）** 保留原命中的弱点/爆头部位并再乘一次部位倍率；**剧毒鞭笞（Toxic Lash）**、**补给（Resupply）** 等其余成员强制锁 `1×` 躯干落点。
  * **括号修正**：**补给**直接拷贝命中伤害（为 `1`）；**真理密语**在投射物武器上读取投射物自身面板（并在**爆炸引爆**上补回武器完整元素与物理括号）；**剧毒鞭笞**始终从武器本体行为层重算物理/元素括号，因此在投射物武器与投掷近战上会与军械库面板错位。
* **歧视阶梯（Faction Ladder）**：
  $$\text{武器直伤 } F^1 \;\longrightarrow\; \text{额外段直伤 } F^2 \;\longrightarrow\; \text{额外段持续异常 } F^3$$
* **额外段持续异常（DoT）单跳伤害**：
  $$\text{DoT 单跳} = 0.5 \times \text{额外段伤害} \times (1 + \text{对应元素卡\%}) \times S \times F$$
  * 普通异常读取不含元素卡的 `修正基伤`；**有伤害的额外段**直接以“额外段伤害”本身作为异常基底，把全部元素卡一并带入基底，并叠加第 3 次歧视（$F^3$）。
  * **0 伤害额外段（主要·衰弱）** 不替换基底，直接沿用触发段自身的 `修正基伤`。
* **剧毒鞭笞隐藏物理面板括号（投射物错位公式）**：
  $$\text{卡面括号} = 1 + \Sigma E + \sum_{k \in \{I,P,S\}} w^{\text{卡面}}_k \cdot m_k \qquad\text{vs}\qquad \text{剧毒鞭笞括号} = 1 + \Sigma E + \sum_{k \in \{I,P,S\}} w^{\text{隐藏}}_k \cdot m_k$$
  * 其中 $\Sigma E$ 为总元素卡加成，$m_k$ 为对应物理 Mod / 紫卡物理词条加成，$w^{\text{隐藏}}_k$ 为武器本体行为层中隐藏的冲击 / 穿刺 / 切割占比。

---

## 一、什么是额外打击段（Extra Hit）

在 Warframe 中，绝大多数元素增伤（如 **电击奇兵**、**[猛毒](https://wfsim.app/weapons/Komorex)附加**）只是把百分比**加进武器原本的元素乘区**，与元素 Mod 稀释且不新增伤害数字；而 **额外打击段（Extra Hit）** 完全不同：它在原攻击命中目标的同时，**原地追加一次独立的次级伤害实例**，跳出第二个伤害数字，并独立结算异常触发。

```mermaid
flowchart LR
  A["武器命中实例<br/>含暴击 · 部位 · F¹"] -->|"若致死则截断<br/>不触发额外段"| K["目标死亡（无额外段）"]
  A -->|"目标存活"| B["额外打击段 Extra Hit<br/>× 比例 × 括号修正 × F²"]
  B --> C["独立伤害数字<br/>继承暴击 · 不再滚暴击"]
  B --> D["独立异常结算<br/>强制触发 或 按武器触率"]
  D --> E["持续异常 DoT<br/>以额外段为基底 · 吃 F³"]
```

这一类机制共享 5 条底层铁律：

1. **按弹片/实例逐一触发**：多重射击打出的每一颗弹片、投射物的直击段与爆炸段，都会各自触发一次独立的额外打击段。
2. **致死截断**：如果触发段本身已经把目标击杀，额外打击段不会触发；反之，若额外打击段完成补刀，击杀归属仍计入该武器（可正常触发武器击杀赋能与镀层层数）。
3. **暴击继承而不重滚**：额外段直接乘在已经完成暴击结算的触发段上，因此**会完整继承本次暴击倍率**，但自身不会二次判定暴击，也不会再次触发灵化进化五 **压制损耗（2000% 非暴击）** 滚出 `21×21 = 441×`。
4. **独立触发异常**：额外段拥有自己的单元素伤害包，按成员规则要么 **100% 强制触发**，要么按武器自身触发几率独立判定一次。
5. **走标准目标减伤通道**：额外段是完整的伤害实例，会按自身元素吃目标抗性/弱点与护甲减伤（例如虚空伤对超宏防护天然享受 `×1.5` 弱点加成，毒素伤直接穿盾打血）。

---

## 二、核心公式与歧视三吃阶梯

### 1. 为什么额外段天然多吃一层歧视

额外打击段的结算并不是重新从零拼装武器伤害，而是直接以触发段的伤害为输入，再乘上额外段比例与一层派系歧视：

$$\text{额外段伤害} = \text{触发段伤害} \times \text{额外段比例} \times \text{括号修正} \times \text{二次部位倍率} \times (1 + \text{歧视加成})$$

由于“触发段伤害”内部已经乘过 1 次派系歧视 $F$，额外段外面再乘 1 次，使得整个伤害链自然形成三层阶梯：

| 伤害环节 | 派系歧视幂次 | 满级歧视卡（+55% → $F=1.55$）倍率 | 战吼（+100%）叠加满级歧视（$F=2.55$） |
| :--- | :---: | :---: | :---: |
| 武器直伤命中 | $F^1$ | `1.55×` | `2.55×` |
| 武器普通异常 DoT / 爆炸引爆 | $F^2$ | `2.40×` | `6.50×` |
| **额外打击段直伤** | **$F^2$** | **`2.40×`** | **`6.50×`** |
| **额外打击段挂出的 DoT** | **$F^3$** | **`3.72×`** | **`16.58×`** |

### 2. 真理密语 × 爆炸引爆的直伤三吃链

**爆炸（Blast）** 异常在满 10 层或到期引爆时，会打出一段已经携带 **$F^2$** 的范围伤害，且爆炸引爆自身**不吃元素卡**（元素括号为 `1`）。

在全部额外打击段成员中，**只有真理密语会被爆炸引爆触发**；剧毒鞭笞在命中回调中明确拦截了所有异常来源伤害，补给等其余成员同样不会被爆炸引爆触发。当真理密语在爆炸引爆上触发时，同时做两件事：
1. 在爆炸引爆已有的 $F^2$ 之上再乘 1 次歧视，使**真理密语直伤本身直接达到 $F^3$**；
2. 补回触发武器自身的完整元素与物理括号（把爆炸引爆吃不到的元素卡整包乘回来）。

以修正基伤 `265`（基伤 `100` + `+165%` 基伤）、总元素 `+180%`（`2.80×`）、满级歧视 `+55%`（$F = 1.55$）、`100%` 技能强度（真理密语 `26%`）为例：
* **10 层爆炸引爆本体**（$F^2$、不吃元素）：`3.0 × 265 × 1.55² = 1,910.0`
* **由该引爆触发的真理密语**（$F^3$ + 补回 `2.80×` 元素括号）：`1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2`

单单这一下 `26%` 的真理密语额外段，就直接反超 10 层爆炸引爆本体 **13%**（`1.13×`），更是普通躯干直击触发真理密语（`463.5`）的 **4.65 倍**。

---

## 三、额外段异常的“元素进基底”法则

### 1. 有伤害额外段：直接拿额外段当异常基底

普通武器触发火焰、毒素、电击、毒气异常时，异常基底读取的是**不含元素卡**的 `修正基伤`（Modded Base Damage），元素卡只在后面的元素系数项里出现 1 次。

但**额外打击段挂出的持续异常（DoT）**，直接把 **额外段伤害本身** 当作 `修正基伤`：

$$\text{额外段 DoT 单跳} = 0.5 \times \underbrace{\Big(\text{触发段伤害} \times \text{比例} \times \text{括号修正} \times F\Big)}_{\text{已包含全部元素卡与 } F^2} \times (1 + \text{对应元素卡\%}) \times S \times F$$

这意味着两件极具爆发力的事：
* **所有元素卡（包括火焰、冰冻、电击、复合元素）全部进了 DoT 基底**：平时插冰冻卡不会放大毒素 DoT，但在剧毒鞭笞（或选毒素的补给）下，冰冻卡先把触发段放大，触发段放大额外段，额外段再成为毒素 DoT 基底。
* **同元素卡双吃**：给武器插 `+90% 毒素` 卡，先通过总元素括号放大剧毒鞭笞额外段，再在额外段强制挂出的毒素 DoT 公式里乘一次 `(1 + 0.90)`。

### 2. 0 伤害额外段（主要·衰弱）的基底回退

**主要·衰弱（Primary Debilitate）** 触发复合元素拆分时，本质上是一次 **0% 伤害、100% 强制挂出拆分子元素的额外打击段**。

因为 0 伤害没有替换基底，它挂出的火焰、毒素、电击异常**沿用触发段自身的 `修正基伤`**（不含元素卡），但依然沿着额外段链路结算第 3 层派系歧视（$F^3$）。因此可以归纳成一条统一法则：
> **有伤害的额外段，用自身伤害替换异常基底；0 伤害的额外段不替换基底，直接沿用上一层的修正基伤。**

### 3. 完整手算例：剧毒鞭笞 30% 如何反超普通毒素异常

假设一把即中武器基础伤害 `100`，配卡 `+165% 基伤`（`2.65×`）、`+90% 冰冻` + `+90% 毒素`（总元素 `+180%`，即 `2.80×`）、`+55% 派系歧视`（$F = 1.55$），战甲技能强度 `100%`（剧毒鞭笞比例 `30%`），未暴击击中无甲躯干：

| 伤害项 | 算式 | 单次 / 单跳伤害 | 6 跳总伤 | 歧视幂次 |
| :--- | :--- | :---: | :---: | :---: |
| 修正基伤 | `100 × 2.65` | `265.0` | — | — |
| 武器直伤 | `265 × 2.80 × 1.55` | **`1,150.1`** | — | $F^1$ |
| 武器普通毒素 DoT | `0.5 × 265 × (1 + 0.90) × 1.55²` | `604.8` | `3,629.0` | $F^2$ |
| 剧毒鞭笞额外段直伤 | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | $F^2$ |
| **剧毒鞭笞强制毒素 DoT** | `0.5 × 534.8 × (1 + 0.90) × 1.55` | **`787.5`** | **`4,724.9`** | **$F^3$** |

哪怕剧毒鞭笞只按 `30%` 比例触发，其强制毒素单跳（`787.5`）已经比武器本体毒素异常（`604.8`）高出 **30.2%**；一旦堆到 `200%` 强度（`60%` 比例），单跳直接飙至 `1,575.0`，达到普通毒素异常的 **2.6 倍**。

---

## 四、全成员横向对照与真理密语的武器化机制

### 1. 主流额外打击段成员一览

| 成员来源 | 基础比例（100% 强度） | 元素类型 | 异常触发 | 弱点双吃 | 吃隐藏物理面板 | 爆炸引爆触发 | 特殊规则 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **剧毒鞭笞（Saryn 3）** | 枪械 `30%` / 近战 `60%` | 毒素 | **100% 强制** | 否（锁 `1×`） | **是（始终读武器行为层）** | 否 | **近战比例翻倍** |
| **真理密语（Xaku 1）** | `26%` | 虚空 | 单次滚武器触发率（上限 1 层） | **是（双吃部位）** | **否（投射物读投射物本身）** | **是（$F^3$ + 补元素括号）** | 绑定原武器实体结算；自动静音剧毒鞭笞防套娃 |
| **补给（Cyte-09 2）** | 常规 `25%` / 狙击 `50%` | 自选 10 种元素 | **100% 强制** | 否（锁 `1×`） | **否（直接拷贝）** | 否 | 仅枪械装填弹匣生效 |
| **主要·衰弱** | `0%`（纯附加异常） | 拆分后的单元素 | **100% 强制** | 否 | 否（0 伤害） | 否 | 仅主武器；10 层复合异常触发 |
| **近战·刃影** | `100%`（仅黄暴触发） | 与挥砍相同 | **独立重滚暴与触发** | 否 | 否（重放挥砍） | 否 | 仅基础暴击触发，歧视仅吃 1 次 |
| **近战·侵染** | 对应元素自身占比 | 触发的同种元素异常 | **100% 强制扩散** | 否 | 否（读受击目标异况） | 否 | 范围扩散吃 $F^2$，扩散 DoT 吃 $F^3$ |

### 2. 为什么真理密语实际被当作“原武器再开一枪”

**真理密语**在所有额外打击段里结构最独特：它不是往武器上挂一个常规元素词条，而是在命中回调里**现场构造一份绑定到原武器实体与当前开火形态索引的完整武器伤害包**，直接送入目标的武器受击通道结算。这一架构带来了 5 条决定性特征：

1. **全游戏唯一双吃弱点与爆头倍率**：真理密语把原命中的身体部位直接拷贝给虚空伤害包（而剧毒鞭笞显式强制写入躯干部位 `1×`）。以 `1,000` 基础躯干伤害、`3×` 爆头倍率、满级歧视 `+55%`（$F = 1.55$，直击爆头 `4,650`）为例：
   * **剧毒鞭笞（30%，锁 `1×` 部位）**：`4,650 × 0.30 × 1.0 × 1.55 = 2,162.3`
   * **真理密语（26%，二次乘 `3×` 部位）**：`4,650 × 0.26 × 3.0 × 1.55 = 5,621.9`（直接反超剧毒鞭笞 **2.60 倍**）
2. **仅拦截常规 DoT、放行爆炸引爆**：剧毒鞭笞检查了“必须是非异常来源的直接命中”，从而挡住了爆炸引爆；真理密语没有这道过滤，所以**爆炸引爆会带着原武器身份触发真理密语**，在 $F^2$ 的爆炸引爆上再叠出 $F^3$ 虚空直伤并补回全武器元素括号，同时挂出的**虚空磁吸泡**会把后续弹片、穿透与弹射投射物继续拉回目标，形成爆炸 AoE 与磁吸泡的正反馈。
3. **投射物武器走投射物分支，不踩隐藏面板坑**：真理密语在重建括号前会先判断当前开火行为是否绑定了投射物实体——非投射物走武器本体行为层，**投射物武器直接读取投射物本体面板**，因此不会像剧毒鞭笞那样读到武器行为层的隐藏默认比例。
4. **单次独立触发判定（上限 1 层）**：真理密语按武器当前触发几率做一次随机判定，即使武器触发率超过 100%，每次真理密语最多也只挂 1 层虚空异常。
5. **防套娃与防双滚保护**：出手前真理密语会自动临时静音自身与剧毒鞭笞的命中监听（避免两者互相无限触发），并临时将原武器的非暴击增伤（**压制损耗**）置零，结算完毕立刻恢复。

### 3. 近战·侵染与近战·刃影的两条特例

* **近战·侵染（Melee Influence）** 在歧视阶梯上完全属于 Extra Hit 家族（扩散伤害吃 $F^2$，扩散挂出的 DoT 吃 $F^3$），但它有两条专属规则：
  1. **异况超量（CO）只数主受击目标的异常数**：周围 20m 被扩散波及的敌人身上挂了多少异常，不会重算进扩散伤害；
  2. **扩散 DoT 沿用原挥砍的基底**：它不是“用扩散段替换基底”，而是原挥砍异常向周围再推一层歧视（$F^3$）。
* **近战·刃影（Melee Duplicate）** 仅在打出基础黄暴（1 级暴击）时重放一次完整攻击，第二次攻击独立判定暴击与触发，且派系歧视只按普通挥砍吃 1 次，不进入 $F^2 / F^3$ 阶梯。

---

## 五、核心揭秘：剧毒鞭笞与投射物“隐藏物理面板”错位

很多玩家在使用 **剧毒鞭笞** 搭配投射物武器时，会遇到完全违背直觉的现象：给一把 **100% 冲击** 的火箭筒插 `+120% 冲击` 卡，剧毒鞭笞几乎不涨；反手插一张卡面加成为 0 的 `+120% 穿刺` 卡，剧毒鞭笞伤害却暴涨三成以上。

这并不是随机现象，而是由投射物武器的双层数据结构与剧毒鞭笞的取值路径直接决定的。

### 1. 为什么会出现“卡面 vs 隐藏面板”错位

在 Warframe 的武器定义中，每一种开火模式都包含武器本体层的**攻击行为面板（Impact AttackData）**：
* **即中武器与射线武器**直接用这一层面板结算伤害，因此“军械库卡面”与“武器行为层”永远 100% 一致，不会错位。
* **投射物武器（弓箭、弩、火箭筒、榴弹、能量弹、投掷副手、[战刃](https://wfsim.app/weapons/Glaive)投掷等）** 开火后会生成独立的**投射物实体**——军械库显示的伤害分布、直击伤害与爆炸伤害，全都来自投射物实体自身。武器本体层那份面板平时根本不参与直伤结算，于是大量武器直接沿用了**默认模板（1/3 冲击、1/3 穿刺、1/3 切割）** 或 **母模板遗留的旧物理/纯元素分布**。

```mermaid
flowchart TB
  W["投射物武器开火"] --> P["投射物实体面板<br/>（军械库显示 · 直伤与爆炸）"]
  W --> B["武器本体行为层 AttackData<br/>（隐藏默认 / 继承模板）"]
  P -->|"直接拷贝命中"| R["补给（Cyte-09）<br/>完全跟随卡面分布"]
  P -->|"检测投射物分支"| X["真理密语（Xaku）<br/>读取投射物面板"]
  B -->|"始终读取武器行为层"| T["剧毒鞭笞（Saryn）<br/>按隐藏物理占比重算括号"]
```

剧毒鞭笞在汇总 Mod 括号时**始终读取当前激活的武器本体行为层面板**（不区分是否发射投射物）：
* **元素卡（火焰 / 冰冻 / 电击 / 毒素）** 按总伤等比叠加，不依赖内部物理占比，因此不受错位影响；
* **物理卡（冲击 / 穿刺 / 切割 Mod 及紫卡物理词条）** 严格乘以 **武器本体行为层中对应的隐藏物理占比 $w^{\text{隐藏}}_k$**，完全无视投射物卡面！

### 2. 三大主动技能的取值路径对照

| 主动技能 | 投射物武器括号来源 | 受隐藏物理面板错位影响？ |
| :--- | :--- | :---: |
| **剧毒鞭笞（Saryn 3）** | 始终读武器本体行为层 $1 + \Sigma E + \sum w^{\text{隐藏}}_k m_k$ | **是（核心影响）** |
| **真理密语（Xaku 1）** | 先查投射物实体，投射物走投射物面板，非投射物走行为层 | **否（走投射物自身面板）** |
| **补给（Cyte-09 2）** | 直接按比例拷贝已落地命中的伤害数值 | **否（完全跟随卡面）** |

### 3. 经典手算例：阿利乌双枪 Prime 插冲击卡 vs 穿刺卡

**[阿利乌双枪 Prime](https://wfsim.app/weapons/Akarius_Prime)** 的火箭直击在军械库卡面上是 **100% 冲击**（`0% 穿刺 / 0% 切割`），但武器本体行为层的隐藏面板是 **`10% 冲击 / 80% 穿刺 / 10% 切割`**。

以归一化基伤 `100`、已装 `+180%` 元素卡（基础括号 `2.80`）、派系歧视 `1.0` 为基准，对比再额外插一张 `+120%` 物理卡时，**剧毒鞭笞（30%）** 与 **补给（25%）** 的变化：

| 配卡变动 | 卡面括号 | 火箭直伤 | 隐藏括号 | 剧毒鞭笞（30%） | 相对基准 | 补给（25%） | 相对基准 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| 基准（仅 `+180%` 元素） | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% 冲击**（**强力猛击**） | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% 穿刺**（**枪膛**） | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% 切割**（**致残枪弹**） | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |

同一把武器，卡面零穿刺，插 **枪膛（+120% 穿刺）** 对火箭直伤 0 提升，却让剧毒鞭笞及其强制毒素 DoT 暴涨 **+34.3%**；而看似最契合卡面的 **强力猛击（+120% 冲击）**，只给剧毒鞭笞带来了 **+4.3%** 的微弱增幅。

### 4. 全游戏 271 个错位形态的 6 大隐藏分布模式

全武器库中共有 **271 个武器形态（覆盖 219 把不同武器）** 存在“卡面与武器本体隐藏面板错位”，全部归为以下 6 类：

| 隐藏模式 | 形态数 | 隐藏物理占比（冲 / 穿 / 切） | 典型代表武器 |
| :--- | :---: | :---: | :--- |
| **默认三等分模板** | `182` | `33.3% / 33.3% / 33.3%` | [迅发电浆炮 Prime](https://wfsim.app/weapons/Acceltra_Prime)、[赤毒·布拉玛](https://wfsim.app/weapons/Kuva_Bramma)、[赤毒·沙皇](https://wfsim.app/weapons/Kuva_Zarr)、[螺钉步枪 Prime](https://wfsim.app/weapons/Boltor_Prime)、[奏凯](https://wfsim.app/weapons/Laetum)（灵化）、[凤殁](https://wfsim.app/weapons/Phenmor)（普通）、[赤毒·怒雷](https://wfsim.app/weapons/Kuva_Ayanga)、[翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)（蓄力）、[捕月](https://wfsim.app/weapons/catchmoon_primary)、全部 13 把[战刃](https://wfsim.app/weapons/Glaive)/投掷近战 |
| **自定义继承分布** | `49` | 各自继承的固定比例 | [阿利乌双枪 Prime](https://wfsim.app/weapons/Akarius_Prime)（`10/80/10`）、[奏凯](https://wfsim.app/weapons/Laetum)普通（`10/80/10`）、[逐枭](https://wfsim.app/weapons/Felarx)普通（`28/42/30`）、[电幻步枪 Prime](https://wfsim.app/weapons/Alternox_Prime)（`75/15/10`）、[赤毒·邪眼](https://wfsim.app/weapons/Kuva_Chakkhurr)（`37/29/34`）、[墓指](https://wfsim.app/weapons/tombfinger_primary)（`0/50/50`）、[邪莫斯](https://wfsim.app/weapons/Zymos)（`43/10/47`）、[极速电磁步枪](https://wfsim.app/weapons/Velocitus)（`40/35/25`） |
| **纯冲击（100% 冲击）** | `27` | `100% / 0% / 0%` | [赤毒·食人女魔](https://wfsim.app/weapons/Kuva_Ogris)、[葬铭 Prime](https://wfsim.app/weapons/Epitaph_Prime)、[兰卡](https://wfsim.app/weapons/Lanka)、[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)（灵化爆炸）、[凤殁](https://wfsim.app/weapons/Phenmor)（灵化）、[棱晶·安格斯壮](https://wfsim.app/weapons/Prisma_Angstrum)（灵化）、[米特尔](https://wfsim.app/weapons/Miter)（普通）、[终幕·低音爆囊](https://wfsim.app/weapons/Coda_Bassocyst)、[噬蛇弩 Prime](https://wfsim.app/weapons/Nagantaka_Prime)（次要） |
| **纯元素零物理（0%）** | `10` | `0% / 0% / 0%` | [碎裂者 Prime](https://wfsim.app/weapons/Astilla_Prime)、[逐枭](https://wfsim.app/weapons/Felarx)（灵化）、[塞多 Prime](https://wfsim.app/weapons/Cedo_Prime)（次要）、[武使之力](https://wfsim.app/weapons/Battacor)、[科林斯](https://wfsim.app/weapons/Corinth)（次要）、[圣英](https://wfsim.app/weapons/Afentis)（普通）——**插任何物理卡对剧毒鞭笞均 0 加成** |
| **纯切割（100% 切割）** | `2` | `0% / 0% / 100%` | [猛毒](https://wfsim.app/weapons/Komorex)、[辐光弩炮](https://wfsim.app/weapons/Mandonel)（普通）——**卡面未必纯切，但剧毒鞭笞 100% 吃满切割卡** |
| **纯穿刺（100% 穿刺）** | `1` | `0% / 100% / 0%` | [哈帕克](https://wfsim.app/weapons/Harpak)（次要鱼叉） |

### 5. 同一把武器切换形态，隐藏面板直接翻转

多形态武器（灵化、次要开火、元素切换、[战刃](https://wfsim.app/weapons/Glaive)投掷）在切换模式时会切换对应的行为槽位，因此**同一把武器在不同形态下的隐藏物理面板会彻底反转**：

* **[逐枭](https://wfsim.app/weapons/Felarx)**：普通形态隐藏 `28% 冲 / 42% 穿 / 30% 切`；进入**灵化形态**后切为纯腐蚀模板 **`0% / 0% / 0%`**，物理 Mod 对剧毒鞭笞彻底失效。
* **[奏凯](https://wfsim.app/weapons/Laetum)**：普通形态隐藏 `10% 冲 / 80% 穿 / 10% 切`；进入**灵化形态**后切为默认 **`33.3% / 33.3% / 33.3%`**。
* **[凤殁](https://wfsim.app/weapons/Phenmor)**：普通形态隐藏 `33.3% / 33.3% / 33.3%`；进入**灵化形态**后切为 **`100% 冲击`**。
* **[安格斯壮](https://wfsim.app/weapons/Angstrum) / [棱晶·安格斯壮](https://wfsim.app/weapons/Prisma_Angstrum)**：普通形态隐藏 `33.3% / 33.3% / 33.3%`；进入**灵化形态**后切为 **`100% 冲击`**。
* **[米特尔](https://wfsim.app/weapons/Miter)**：普通锯片隐藏 **`100% 冲击`**；进入**灵化形态**后变为 **`33.3% / 33.3% / 33.3%`**。
* **[豪猪 Prime](https://wfsim.app/weapons/Hystrix_Prime)**：切换四种元素飞镖时，**毒素镖**隐藏 `60% 冲 / 10% 穿 / 30% 切`，而**冰冻 / 火焰 / 电击镖**全部变为 **`33.3% / 33.3% / 33.3%`**（而其卡面实际是 `6% 冲 / 86% 穿 / 8% 切`）。
* **[电幻步枪 Prime](https://wfsim.app/weapons/Alternox_Prime)**：主要开火隐藏 `75% 冲 / 15% 穿 / 10% 切`（卡面纯电 0 物理！）；次要光球切为 **`33.3% / 33.3% / 33.3%`**。
* **[风鸣](https://wfsim.app/weapons/Aeolak)**：主要开火隐藏 `33.3% / 33.3% / 33.3%`；次要榴弹切为 `37% 冲 / 29% 穿 / 34% 切`。
* **[战刃 Prime](https://wfsim.app/weapons/Glaive_Prime) / [驱魔之刃](https://wfsim.app/weapons/Xoris) / [恶狼战锤](https://wfsim.app/weapons/Wolf_Sledge)等 13 把投掷近战**：普通近战挥砍正常读取卡面物理分布；**蓄力投掷与引爆**切到投掷行为槽位，隐藏分布变为 **`33.3% / 33.3% / 33.3%`**（同时剧毒鞭笞仍对近战保持 2 倍比例）。

---

## 六、实战配卡常见误区

1. **给剧毒鞭笞纯堆物理卡不如堆元素与歧视**：即使命中了隐藏 `100%` 物理槽位，物理卡对普通直伤和额外段都只加进元素总括号内，而**元素卡既放大直伤又放大额外段且同元素双吃毒素 DoT**，**派系歧视更在 DoT 上呈 $F^3$ 立方增长**；物理紫卡/负面物理词条才是排查隐藏错位时的最大收益/避坑点。
2. **负物理紫卡对投射物武器剧毒鞭笞影响远超预期**：如果一把投射物武器卡面没有某种物理（例如纯电的 **[电幻步枪 Prime](https://wfsim.app/weapons/Alternox_Prime)** 或 **[兰卡](https://wfsim.app/weapons/Lanka)**），看似无伤的 `-冲击` 紫卡在剧毒鞭笞下会直接扣减隐藏括号（[兰卡](https://wfsim.app/weapons/Lanka)隐藏 100% 冲击，`-100% 冲击` 会把剧毒鞭笞括号里的 `1` 直接拉低！）。
3. **补给选毒 vs 剧毒鞭笞的差异**：Cyte-09 **补给** 选毒素同样具备 `100% 强制毒素 + 元素进基底 + F³`，且对狙击枪高达 `50%` 比例，同时**完全不受投射物隐藏物理面板错位影响**。
4. **不要指望额外段二次触发非暴击 2000%**：**[奏凯](https://wfsim.app/weapons/Laetum) / [凤殁](https://wfsim.app/weapons/Phenmor) / [逐枭](https://wfsim.app/weapons/Felarx)** 的 **压制损耗** 只由原命中判定一次，额外段继承该次 `21×` 倍率，但不会二次滚动（真理密语在结算瞬间会显式屏蔽该词条）。

---

## 七、核心结论一览

| 关键问题 | 机制结论 |
| :--- | :--- |
| 额外段与普通元素 Buff 的本质区别？ | 独立二次伤害实例 + 独立异常触发，而非并入武器元素词条稀释。 |
| 派系歧视在额外段里吃几次？ | 直伤 $F^1$ → 额外段直伤 $F^2$ → 额外段 DoT **$F^3$**（真理密语在爆炸引爆上直伤即达 $F^3$）。 |
| 为什么额外段挂出的 DoT 伤害极高？ | 有伤害额外段把**含全部元素卡的额外段伤害本身**当作 DoT 基底，实现元素进基底 + 同元素双吃 + $F^3$。 |
| 为什么真理密语机制最特殊？ | 现场构造绑定原武器实体的虚拟武器伤害包：唯一双吃弱点部位、唯一被爆炸引爆触发（$F^3$ + 补回元素括号），且投射物武器走投射物面板、不踩隐藏物理面板坑。 |
| 剧毒鞭笞读的“隐藏面板”到底是什么？ | 武器本体行为层的默认/继承 `AttackData`；即中/射线武器与卡面一致，投射物与投掷近战共 **271 个形态** 发生错位。 |
| 哪些额外段不受隐藏物理面板错位影响？ | **真理密语**（投射物分支读投射物本身）与 **Cyte-09 补给**（直接拷贝落地伤害）。 |

## 附录：全武器隐藏物理面板错位完整索引

### 自定义继承隐藏占比（49）

| 武器 | 形态 | 槽位 | 卡面物理 (冲/穿/切) | 隐藏读取 (冲/穿/切) |
| --- | :---: | :---: | :---: | :---: |
| [信条·纵横双枪](https://wfsim.app/weapons/Tenet_Diplos) | 瞄准 | 副武器 | 40% / 32% / 28% | 43% / 10% / 47% |
| [双子小精灵](https://wfsim.app/weapons/Twin_Gremlins) | — | 副武器 | 33.3% / 33.3% / 33.3% | 10% / 70% / 20% |
| [哈帕克](https://wfsim.app/weapons/Harpak) | 普通 | 主武器 | 10% / 75% / 15% | 75% / 15% / 10% |
| [噬蛇弩](https://wfsim.app/weapons/Nagantaka) | 普通 | 主武器 | 1% / 9% / 90% | 15% / 70% / 15% |
| [噬蛇弩 Prime](https://wfsim.app/weapons/Nagantaka_Prime) | 普通 | 主武器 | 1% / 9% / 90% | 15% / 70% / 15% |
| [墓指](https://wfsim.app/weapons/tombfinger_primary) | — | 主武器 | 72.9% / 0% / 0% | 0% / 50% / 50% |
| [墓指](https://wfsim.app/weapons/tombfinger_secondary) | — | 副武器 | 42.5% / 26.6% / 0% | 0% / 50% / 50% |
| [奏凯](https://wfsim.app/weapons/Laetum) | 普通 | 副武器 | 40% / 0% / 60% | 10% / 80% / 10% |
| [巨浪](https://wfsim.app/weapons/Fluctus) | — | 重型枪械 | 20% / 10% / 70% | 10% / 10% / 80% |
| [巴什穆](https://wfsim.app/weapons/Basmu) | — | 主武器 | 0% / 0% / 0% | 35% / 35% / 30% |
| [巴兹火枪](https://wfsim.app/weapons/Buzlok) | 普通 | 主武器 | 50% / 40% / 10% | 80% / 15% / 5% |
| [布里斯提卡 Prime](https://wfsim.app/weapons/Ballistica_Prime) | 普通 | 副武器 | 5% / 55% / 40% | 15% / 70% / 15% |
| [悦音 Prime](https://wfsim.app/weapons/Euphona_Prime) | — | 副武器 | 90% / 5% / 5% | 10% / 80% / 10% |
| [旋刃飞刀](https://wfsim.app/weapons/Spira) | — | 副武器 | 10% / 60% / 30% | 10% / 85% / 5% |
| [暴乱-848](https://wfsim.app/weapons/Riot-848) | — | 副武器 | 0% / 100% / 0% | 25% / 25% / 50% |
| [极速电磁步枪](https://wfsim.app/weapons/Velocitus) | — | 重型枪械 | 25% / 25% / 25% | 40% / 35% / 25% |
| [棱晶·双子小精灵](https://wfsim.app/weapons/Prisma_Twin_Gremlins) | — | 副武器 | 11% / 47% / 42% | 10% / 70% / 20% |
| [横痃重炮](https://wfsim.app/weapons/Bubonico) | 普通 | 主武器 | 4.9% / 31.7% / 46.3% | 40% / 35% / 25% |
| [毒芽](https://wfsim.app/weapons/Zakti) | — | 副武器 | 40% / 60% / 0% | 25% / 25% / 50% |
| [毒芽 Prime](https://wfsim.app/weapons/Zakti_Prime) | — | 副武器 | 40% / 60% / 0% | 25% / 25% / 50% |
| [灭杀者](https://wfsim.app/weapons/Trumna) | 次要 | 主武器 | 100% / 0% / 0% | 40% / 5% / 55% |
| [灭杀者 Prime](https://wfsim.app/weapons/Trumna_Prime) | 次要 | 主武器 | 100% / 0% / 0% | 40% / 5% / 55% |
| [电幻步枪](https://wfsim.app/weapons/Alternox) | 普通 | 主武器 | 0% / 0% / 0% | 75% / 15% / 10% |
| [电幻步枪 Prime](https://wfsim.app/weapons/Alternox_Prime) | 普通 | 主武器 | 0% / 0% / 0% | 75% / 15% / 10% |
| [石晶之花](https://wfsim.app/weapons/Steflos) | — | 主武器 | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [石晶之花 Prime](https://wfsim.app/weapons/Steflos_Prime) | — | 主武器 | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [终幕·血肢](https://wfsim.app/weapons/Coda_Hema) | — | 主武器 | 0% / 0% / 0% | 25% / 25% / 50% |
| [舍杜](https://wfsim.app/weapons/Shedu) | — | 主武器 | 0% / 0% / 0% | 40% / 35% / 25% |
| [苦痛·德特昂](https://wfsim.app/weapons/Mara_Detron) | — | 副武器 | 0% / 0% / 0% | 50% / 25% / 25% |
| [葛拉特勒](https://wfsim.app/weapons/Grattler) | — | 重型枪械 | 10% / 80% / 10% | 40% / 35% / 25% |
| [蕈菇](https://wfsim.app/weapons/Arbucep) | — | 重型枪械 | 0% / 0% / 0% | 40% / 35% / 25% |
| [血肢](https://wfsim.app/weapons/Hema) | — | 主武器 | 0% / 0% / 0% | 25% / 25% / 50% |
| [诸葛连弩](https://wfsim.app/weapons/Zhuge) | — | 主武器 | 5% / 75% / 20% | 15% / 70% / 15% |
| [诸葛连弩 Prime](https://wfsim.app/weapons/Zhuge_Prime) | — | 主武器 | 20% / 45% / 35% | 15% / 70% / 15% |
| [豪猪](https://wfsim.app/weapons/Hystrix) | 普通 | 副武器 | 6% / 86% / 8% | 60% / 10% / 30% |
| [豪猪 Prime](https://wfsim.app/weapons/Hystrix_Prime) | 普通 | 副武器 | 6% / 86% / 8% | 60% / 10% / 30% |
| [赘骨](https://wfsim.app/weapons/Onos) | — | 副武器 | 0% / 100% / 0% | 30% / 70% / 0% |
| [赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler) | — | 重型枪械 | 10% / 80% / 10% | 40% / 35% / 25% |
| [赤毒·邪眼](https://wfsim.app/weapons/Kuva_Chakkhurr) | — | 主武器 | 100% / 0% / 0% | 37% / 29% / 34% |
| [逐枭](https://wfsim.app/weapons/Felarx) | 普通 | 主武器 | 20% / 36% / 44% | 28% / 42% / 30% |
| [邪莫斯](https://wfsim.app/weapons/Zymos) | — | 副武器 | 40% / 60% / 0% | 43% / 10% / 47% |
| [阿利乌双枪](https://wfsim.app/weapons/Akarius) | — | 副武器 | 100% / 0% / 0% | 10% / 80% / 10% |
| [阿利乌双枪 Prime](https://wfsim.app/weapons/Akarius_Prime) | — | 副武器 | 100% / 0% / 0% | 10% / 80% / 10% |
| [阿提卡](https://wfsim.app/weapons/Attica) | — | 主武器 | 5% / 75% / 20% | 15% / 70% / 15% |
| [雷霆](https://wfsim.app/weapons/Fulmin) | — | 主武器 | 20% / 0% / 0% | 40% / 5% / 55% |
| [雷霆 Prime](https://wfsim.app/weapons/Fulmin_Prime) | — | 主武器 | 20% / 0% / 0% | 40% / 5% / 55% |
| [风鸣](https://wfsim.app/weapons/Aeolak) | 次要 | 主武器 | 60% / 10% / 30% | 37% / 29% / 34% |
| [魔典](https://wfsim.app/weapons/Grimoire) | 次要 | 副武器 | 0% / 0% / 0% | 43% / 10% / 47% |
| [黑鸦 Prime](https://wfsim.app/weapons/Corvas_Prime) | — | 重型枪械 | 44.8% / 0% / 0% | 80% / 10% / 10% |

### 纯冲击（100% / 0% / 0%）（27）

| 武器 | 形态 | 槽位 | 卡面物理 (冲/穿/切) | 隐藏读取 (冲/穿/切) |
| --- | :---: | :---: | :---: | :---: |
| [保障·潘塔](https://wfsim.app/weapons/Secura_Penta) | 爆炸 | 主武器 | 0% / 0% / 0% | 100% / 0% / 0% |
| [兰卡](https://wfsim.app/weapons/Lanka) | — | 主武器 | 0% / 0% / 0% | 100% / 0% / 0% |
| [净化者 1](https://wfsim.app/weapons/Purgator_1) | — | 主武器 | 45% / 55% / 0% | 100% / 0% / 0% |
| [凤殁](https://wfsim.app/weapons/Phenmor) | 灵化 | 主武器 | 0% / 0% / 57.1% | 100% / 0% / 0% |
| [噬蛇弩](https://wfsim.app/weapons/Nagantaka) | 次要 | 主武器 | 1% / 9% / 90% | 100% / 0% / 0% |
| [噬蛇弩 Prime](https://wfsim.app/weapons/Nagantaka_Prime) | 次要 | 主武器 | 1% / 9% / 90% | 100% / 0% / 0% |
| [嫣红·潘塔](https://wfsim.app/weapons/Carmine_Penta) | 爆炸 | 主武器 | 0% / 0% / 0% | 100% / 0% / 0% |
| [安格斯壮](https://wfsim.app/weapons/Angstrum) | 灵化 | 副武器 | 0% / 0% / 0% | 100% / 0% / 0% |
| [巴兹火枪](https://wfsim.app/weapons/Buzlok) | 次要 | 主武器 | 0% / 100% / 0% | 100% / 0% / 0% |
| [征服榴炮](https://wfsim.app/weapons/Tonkor) | — | 主武器 | 0% / 100% / 0% | 100% / 0% / 0% |
| [拉特昂](https://wfsim.app/weapons/Latron) | 灵化爆炸 | 主武器 | 0% / 50% / 0% | 100% / 0% / 0% |
| [拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime) | 灵化爆炸 | 主武器 | 0% / 50% / 0% | 100% / 0% / 0% |
| [拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith) | 灵化爆炸 | 主武器 | 0% / 50% / 0% | 100% / 0% / 0% |
| [棱晶·安格斯壮](https://wfsim.app/weapons/Prisma_Angstrum) | 灵化 | 副武器 | 0% / 0% / 0% | 100% / 0% / 0% |
| [潘塔](https://wfsim.app/weapons/Penta) | 爆炸 | 主武器 | 0% / 0% / 0% | 100% / 0% / 0% |
| [猎豹](https://wfsim.app/weapons/Panthera) | — | 主武器 | 20% / 10% / 70% | 100% / 0% / 0% |
| [猎豹 Prime](https://wfsim.app/weapons/Panthera_Prime) | — | 主武器 | 20% / 10% / 70% | 100% / 0% / 0% |
| [米特尔](https://wfsim.app/weapons/Miter) | 蓄力 | 主武器 | 5% / 5% / 90% | 100% / 0% / 0% |
| [终幕·低音爆囊](https://wfsim.app/weapons/Coda_Bassocyst) | — | 主武器 | 0% / 0% / 0% | 100% / 0% / 0% |
| [绘墨](https://wfsim.app/weapons/Enkaus) | 次要 | 主武器 | 0% / 25% / 0% | 100% / 0% / 0% |
| [艾弗旺-8 火星](https://wfsim.app/weapons/EFV-8_Mars) | 蓄力 | 副武器 | 26.7% / 73.3% / 0% | 100% / 0% / 0% |
| [葬铭](https://wfsim.app/weapons/Epitaph) | — | 副武器 | 40% / 15% / 45% | 100% / 0% / 0% |
| [葬铭 Prime](https://wfsim.app/weapons/Epitaph_Prime) | — | 副武器 | 40% / 15% / 45% | 100% / 0% / 0% |
| [赤毒·征服榴炮](https://wfsim.app/weapons/Kuva_Tonkor) | — | 主武器 | 0% / 100% / 0% | 100% / 0% / 0% |
| [赤毒·食人女魔](https://wfsim.app/weapons/Kuva_Ogris) | — | 主武器 | 70% / 30% / 0% | 100% / 0% / 0% |
| [金工火枪](https://wfsim.app/weapons/Vulklok) | — | 同伴武器 | 0% / 0% / 0% | 100% / 0% / 0% |
| [食人女魔](https://wfsim.app/weapons/Ogris) | — | 主武器 | 0% / 0% / 0% | 100% / 0% / 0% |

### 纯元素零物理（0% / 0% / 0%）（10）

| 武器 | 形态 | 槽位 | 卡面物理 (冲/穿/切) | 隐藏读取 (冲/穿/切) |
| --- | :---: | :---: | :---: | :---: |
| [圣英](https://wfsim.app/weapons/Afentis) | 普通 | 主武器 | 20% / 60% / 20% | 0% / 0% / 0% |
| [圣英 Prime](https://wfsim.app/weapons/Afentis_Prime) | 普通 | 主武器 | 20% / 60% / 20% | 0% / 0% / 0% |
| [塞多](https://wfsim.app/weapons/Cedo) | 次要 | 主武器 | 0% / 0% / 100% | 0% / 0% / 0% |
| [塞多 Prime](https://wfsim.app/weapons/Cedo_Prime) | 次要 | 主武器 | 0% / 0% / 100% | 0% / 0% / 0% |
| [武使之力](https://wfsim.app/weapons/Battacor) | — | 主武器 | 0% / 36.4% / 0% | 0% / 0% / 0% |
| [碎裂者](https://wfsim.app/weapons/Astilla) | — | 主武器 | 100% / 0% / 0% | 0% / 0% / 0% |
| [碎裂者 Prime](https://wfsim.app/weapons/Astilla_Prime) | — | 主武器 | 100% / 0% / 0% | 0% / 0% / 0% |
| [科林斯](https://wfsim.app/weapons/Corinth) | 次要 | 主武器 | 100% / 0% / 0% | 0% / 0% / 0% |
| [逐枭](https://wfsim.app/weapons/Felarx) | 灵化 | 主武器 | 33.3% / 0% / 0% | 0% / 0% / 0% |
| [镰刃刺](https://wfsim.app/weapons/Scyotid) | 普通 | 副武器 | 0% / 20% / 0% | 0% / 0% / 0% |

### 纯切割（0% / 0% / 100%）（2）

| 武器 | 形态 | 槽位 | 卡面物理 (冲/穿/切) | 隐藏读取 (冲/穿/切) |
| --- | :---: | :---: | :---: | :---: |
| [猛毒](https://wfsim.app/weapons/Komorex) | — | 主武器 | 10% / 42% / 48% | 0% / 0% / 100% |
| [辐光弩炮](https://wfsim.app/weapons/Mandonel) | — | 重型枪械 | 0% / 22.2% / 0% | 0% / 0% / 100% |

### 纯穿刺（0% / 100% / 0%）（1）

| 武器 | 形态 | 槽位 | 卡面物理 (冲/穿/切) | 隐藏读取 (冲/穿/切) |
| --- | :---: | :---: | :---: | :---: |
| [哈帕克](https://wfsim.app/weapons/Harpak) | 次要 | 主武器 | 40% / 50% / 10% | 0% / 100% / 0% |

### 默认三等分模板（33.3% / 33.3% / 33.3%）（182）

| 武器 | 形态 | 槽位 | 卡面物理 (冲/穿/切) | 隐藏读取 (冲/穿/切) |
| --- | :---: | :---: | :---: | :---: |
| [Aksondol](https://wfsim.app/weapons/Aksondol) | — | 副武器 | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [MK1-帕里斯](https://wfsim.app/weapons/MK1-Paris) | 普通 | 主武器 | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1-帕里斯](https://wfsim.app/weapons/MK1-Paris) | 灵化 | 主武器 | 16.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [MK1-斯特朗](https://wfsim.app/weapons/MK1-Strun) | 灵化 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [MK1-苦无](https://wfsim.app/weapons/MK1-Kunai) | 普通 | 副武器 | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1-苦无](https://wfsim.app/weapons/MK1-Kunai) | 灵化 | 副武器 | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [Nataruk](https://wfsim.app/weapons/Nataruk) | — | 主武器 | 0% / 72% / 28% | 33.3% / 33.3% / 33.3% |
| [Nunchasa](https://wfsim.app/weapons/Nunchasa) | 次要 | 主武器 | 0% / 25% / 25% | 33.3% / 33.3% / 33.3% |
| [Nunchasa](https://wfsim.app/weapons/Nunchasa) | 蓄力 | 主武器 | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [保障·锡斯特双枪](https://wfsim.app/weapons/Secura_Dual_Cestra) | — | 副武器 | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [信条·典客](https://wfsim.app/weapons/Tenet_Envoy) | — | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [信条·德特昂](https://wfsim.app/weapons/Tenet_Detron) | 普通 | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [信条·德特昂](https://wfsim.app/weapons/Tenet_Detron) | 次要 | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [信条·斯派克斯](https://wfsim.app/weapons/Tenet_Spirex) | — | 副武器 | 33.3% / 16.7% / 0% | 33.3% / 33.3% / 33.3% |
| [信条·漫射者](https://wfsim.app/weapons/Tenet_Plinx) | 次要 | 副武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [信条·特拉](https://wfsim.app/weapons/Tenet_Tetra) | 普通 | 主武器 | 22% / 56% / 22% | 33.3% / 33.3% / 33.3% |
| [信条·特拉](https://wfsim.app/weapons/Tenet_Tetra) | 次要 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [信条·纵横双枪](https://wfsim.app/weapons/Tenet_Diplos) | 普通 | 副武器 | 40% / 32% / 28% | 33.3% / 33.3% / 33.3% |
| [信条·量子切割器](https://wfsim.app/weapons/Tenet_Quanta) | 次要 | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [信条·铁晶磁轨炮](https://wfsim.app/weapons/Tenet_Ferrox) | 次要 | 主武器 | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [凤殁](https://wfsim.app/weapons/Phenmor) | 普通 | 主武器 | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [刺吸西诺斯](https://wfsim.app/weapons/Proboscis_Cernos) | — | 主武器 | 37% / 11% / 52% | 33.3% / 33.3% / 33.3% |
| [卡帕压力枪](https://wfsim.app/weapons/Kompressa) | — | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [卡帕压力枪 Prime](https://wfsim.app/weapons/Kompressa_Prime) | — | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [压制者](https://wfsim.app/weapons/Quellor) | 次要 | 主武器 | 42.9% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [原子矿融炮](https://wfsim.app/weapons/Atomos) | 灵化 | 副武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [史特克](https://wfsim.app/weapons/Stug) | 普通 | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [史特克](https://wfsim.app/weapons/Stug) | 灵化 | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [咖玛腕甲枪](https://wfsim.app/weapons/Gammacor) | 灵化 | 副武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [哈利卡](https://wfsim.app/weapons/Halikar) | 投掷 | 近战 | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [哈利卡·亡魂](https://wfsim.app/weapons/Halikar_Wraith) | 投掷 | 近战 | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [啐沫者](https://wfsim.app/weapons/Tysis) | — | 副武器 | 18.4% / 46.9% / 34.7% | 33.3% / 33.3% / 33.3% |
| [圣洁·雷爆信镖](https://wfsim.app/weapons/Sancti_Castanas) | — | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [圣英](https://wfsim.app/weapons/Afentis) | 次要 | 主武器 | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [圣英 Prime](https://wfsim.app/weapons/Afentis_Prime) | 次要 | 主武器 | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [多连穿甲枪](https://wfsim.app/weapons/Multron) | — | 同伴武器 | 0% / 100% / 0% | 33.3% / 33.3% / 33.3% |
| [大久和弓](https://wfsim.app/weapons/Daikyu) | — | 主武器 | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [大久和弓 Prime](https://wfsim.app/weapons/Daikyu_Prime) | — | 主武器 | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [奏凯](https://wfsim.app/weapons/Laetum) | 灵化 | 副武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [孢丝感染枪](https://wfsim.app/weapons/Sporothrix) | — | 主武器 | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [孢射](https://wfsim.app/weapons/sporelacer_primary) | — | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [孢射](https://wfsim.app/weapons/sporelacer_secondary) | — | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [守望者](https://wfsim.app/weapons/Vectis) | 灵化 | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [守望者 Prime](https://wfsim.app/weapons/Vectis_Prime) | 灵化 | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [安格斯壮](https://wfsim.app/weapons/Angstrum) | 蓄力 | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [布里斯提卡](https://wfsim.app/weapons/Ballistica) | 灵化 | 副武器 | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [布里斯提卡](https://wfsim.app/weapons/Ballistica) | 蓄力 | 副武器 | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [布里斯提卡 Prime](https://wfsim.app/weapons/Ballistica_Prime) | 灵化 | 副武器 | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [帕里斯](https://wfsim.app/weapons/Paris) | 普通 | 主武器 | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [帕里斯](https://wfsim.app/weapons/Paris) | 灵化 | 主武器 | 20.6% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [帕里斯 Prime](https://wfsim.app/weapons/Paris_Prime) | 普通 | 主武器 | 2.5% / 80% / 17.5% | 33.3% / 33.3% / 33.3% |
| [帕里斯 Prime](https://wfsim.app/weapons/Paris_Prime) | 灵化 | 主武器 | 19.2% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [幻离子](https://wfsim.app/weapons/Phantasma) | 蓄力 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime) | 蓄力 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [异融西诺斯](https://wfsim.app/weapons/Mutalist_Cernos) | — | 主武器 | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [异融量子枪](https://wfsim.app/weapons/Mutalist_Quanta) | 普通 | 主武器 | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [异融量子枪](https://wfsim.app/weapons/Mutalist_Quanta) | 次要 | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [德拉](https://wfsim.app/weapons/Dera) | — | 主武器 | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [德拉·破坏者](https://wfsim.app/weapons/Dera_Vandal) | — | 主武器 | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [德特昂](https://wfsim.app/weapons/Detron) | — | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [恐惧](https://wfsim.app/weapons/Dread) | 普通 | 主武器 | 5% / 5% / 90% | 33.3% / 33.3% / 33.3% |
| [恐惧](https://wfsim.app/weapons/Dread) | 灵化 | 主武器 | 25% / 0% / 25% | 33.3% / 33.3% / 33.3% |
| [恶狼战锤](https://wfsim.app/weapons/Wolf_Sledge) | 投掷 | 近战 | 51% / 3% / 46% | 33.3% / 33.3% / 33.3% |
| [战刃](https://wfsim.app/weapons/Glaive) | 投掷 | 近战 | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [战刃 Prime](https://wfsim.app/weapons/Glaive_Prime) | 投掷 | 近战 | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [捕月](https://wfsim.app/weapons/catchmoon_primary) | — | 主武器 | 41.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [捕月](https://wfsim.app/weapons/catchmoon_secondary) | — | 副武器 | 36.5% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [斯特朗](https://wfsim.app/weapons/Strun) | 灵化 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [斯特朗 Prime](https://wfsim.app/weapons/Strun_Prime) | 灵化 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [斯特朗·亡魂](https://wfsim.app/weapons/Strun_Wraith) | 灵化 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [旋刃飞刀 Prime](https://wfsim.app/weapons/Spira_Prime) | — | 副武器 | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [晚祷](https://wfsim.app/weapons/Evensong) | — | 主武器 | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [晴日伞](https://wfsim.app/weapons/Higasa) | — | 主武器 | 0% / 60% / 40% | 33.3% / 33.3% / 33.3% |
| [晶能放射器](https://wfsim.app/weapons/Exergis) | — | 主武器 | 3.7% / 22.2% / 48.1% | 33.3% / 33.3% / 33.3% |
| [杀星](https://wfsim.app/weapons/Kulstar) | — | 副武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [枢议·咖玛腕甲枪](https://wfsim.app/weapons/Synoid_Gammacor) | 灵化 | 副武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [枢议·重力奇点拟成枪](https://wfsim.app/weapons/Synoid_Simulor) | — | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [棱晶·安格斯壮](https://wfsim.app/weapons/Prisma_Angstrum) | 蓄力 | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [棱晶·楞次弓](https://wfsim.app/weapons/Prisma_Lenz) | — | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [棱晶·特拉](https://wfsim.app/weapons/Prisma_Tetra) | — | 主武器 | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [棱晶·蛇发女妖](https://wfsim.app/weapons/Prisma_Gorgon) | 灵化 | 主武器 | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [楞次弓](https://wfsim.app/weapons/Lenz) | — | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [横痃重炮](https://wfsim.app/weapons/Bubonico) | 次要 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [歌颂](https://wfsim.app/weapons/Cantare) | — | 副武器 | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [毒刺](https://wfsim.app/weapons/Stinger) | — | 同伴武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [氰毒](https://wfsim.app/weapons/Cyanex) | 普通 | 副武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [氰毒](https://wfsim.app/weapons/Cyanex) | 次要 | 副武器 | 4% / 42% / 54% | 33.3% / 33.3% / 33.3% |
| [沙皇](https://wfsim.app/weapons/Zarr) | 普通 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [沙皇](https://wfsim.app/weapons/Zarr) | 次要 | 主武器 | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [激光步枪](https://wfsim.app/weapons/Laser_Rifle) | — | 同伴武器 | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [激光步枪 Prime](https://wfsim.app/weapons/Prime_Laser_Rifle) | — | 同伴武器 | 10% / 70% / 20% | 33.3% / 33.3% / 33.3% |
| [灵枢](https://wfsim.app/weapons/Orvius) | 投掷 | 近战 | 20% / 5% / 75% | 33.3% / 33.3% / 33.3% |
| [燃焰标枪](https://wfsim.app/weapons/Javlok) | 普通 | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [燃焰标枪](https://wfsim.app/weapons/Javlok) | 次要 | 主武器 | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [特拉](https://wfsim.app/weapons/Tetra) | — | 主武器 | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [猎鹰轮](https://wfsim.app/weapons/Falcor) | 投掷 | 近战 | 8% / 16% / 32% | 33.3% / 33.3% / 33.3% |
| [电幻步枪](https://wfsim.app/weapons/Alternox) | 次要 | 主武器 | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [电幻步枪 Prime](https://wfsim.app/weapons/Alternox_Prime) | 次要 | 主武器 | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [病囊飞刃](https://wfsim.app/weapons/Pathocyst) | 投掷 | 近战 | 17% / 14.9% / 27.1% | 33.3% / 33.3% / 33.3% |
| [祸根](https://wfsim.app/weapons/Scourge) | 次要 | 主武器 | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [祸根 Prime](https://wfsim.app/weapons/Scourge_Prime) | 次要 | 主武器 | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [科林斯 Prime](https://wfsim.app/weapons/Corinth_Prime) | 次要 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [米特尔](https://wfsim.app/weapons/Miter) | 灵化 | 主武器 | 20% / 10% / 70% | 33.3% / 33.3% / 33.3% |
| [红隼](https://wfsim.app/weapons/Kestrel) | 投掷 | 近战 | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [红隼 Prime](https://wfsim.app/weapons/Kestrel_Prime) | 投掷 | 近战 | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [终幕·啐沫者](https://wfsim.app/weapons/Coda_Tysis) | — | 副武器 | 23.7% / 42.1% / 34.2% | 33.3% / 33.3% / 33.3% |
| [终幕·孢丝感染枪](https://wfsim.app/weapons/Coda_Sporothrix) | — | 主武器 | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [终幕·横痃重炮](https://wfsim.app/weapons/Coda_Bubonico) | 次要 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [终幕·病囊飞刃](https://wfsim.app/weapons/Coda_Pathocyst) | 投掷 | 近战 | 16.5% / 15.2% / 26.9% | 33.3% / 33.3% / 33.3% |
| [终极·螺钉双枪](https://wfsim.app/weapons/Telos_Akbolto) | — | 副武器 | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [终极·螺钉步枪](https://wfsim.app/weapons/Telos_Boltor) | 普通 | 主武器 | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [终极·螺钉步枪](https://wfsim.app/weapons/Telos_Boltor) | 灵化 | 主武器 | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [绝望](https://wfsim.app/weapons/Despair) | 普通 | 副武器 | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [绝望](https://wfsim.app/weapons/Despair) | 灵化 | 副武器 | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [绯红·布里斯提卡](https://wfsim.app/weapons/Rakta_Ballistica) | 灵化 | 副武器 | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [绯红·布里斯提卡](https://wfsim.app/weapons/Rakta_Ballistica) | 蓄力 | 副武器 | 5% / 90% / 5% | 33.3% / 33.3% / 33.3% |
| [绯红·西诺斯](https://wfsim.app/weapons/Rakta_Cernos) | — | 主武器 | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [置灵者](https://wfsim.app/weapons/Morgha) | 普通 | 重型枪械 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [置灵者](https://wfsim.app/weapons/Morgha) | 次要 | 重型枪械 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [翠雀](https://wfsim.app/weapons/Larkspur) | 蓄力 | 重型枪械 | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime) | 蓄力 | 重型枪械 | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [苏普拉](https://wfsim.app/weapons/Supra) | — | 主武器 | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [苏普拉·破坏者](https://wfsim.app/weapons/Supra_Vandal) | — | 主武器 | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [苦无](https://wfsim.app/weapons/Kunai) | 普通 | 副武器 | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [苦无](https://wfsim.app/weapons/Kunai) | 灵化 | 副武器 | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [蛇发女妖](https://wfsim.app/weapons/Gorgon) | 灵化 | 主武器 | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [蛇发女妖·亡魂](https://wfsim.app/weapons/Gorgon_Wraith) | 灵化 | 主武器 | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [螺钉双枪](https://wfsim.app/weapons/Akbolto) | — | 副武器 | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [螺钉双枪 Prime](https://wfsim.app/weapons/Akbolto_Prime) | — | 副武器 | 10% / 86% / 4% | 33.3% / 33.3% / 33.3% |
| [螺钉手枪](https://wfsim.app/weapons/Bolto) | — | 副武器 | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [螺钉步枪](https://wfsim.app/weapons/Boltor) | 普通 | 主武器 | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [螺钉步枪](https://wfsim.app/weapons/Boltor) | 灵化 | 主武器 | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [螺钉步枪 Prime](https://wfsim.app/weapons/Boltor_Prime) | 普通 | 主武器 | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [螺钉步枪 Prime](https://wfsim.app/weapons/Boltor_Prime) | 灵化 | 主武器 | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [裸鳃刃](https://wfsim.app/weapons/Cerata) | 投掷 | 近战 | 16.4% / 19.4% / 25.9% | 33.3% / 33.3% / 33.3% |
| [西诺斯](https://wfsim.app/weapons/Cernos) | — | 主武器 | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [西诺斯 Prime](https://wfsim.app/weapons/Cernos_Prime) | — | 主武器 | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [豪猪](https://wfsim.app/weapons/Hystrix) | 冰镖 | 副武器 | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪猪](https://wfsim.app/weapons/Hystrix) | 火镖 | 副武器 | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪猪](https://wfsim.app/weapons/Hystrix) | 电镖 | 副武器 | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪猪 Prime](https://wfsim.app/weapons/Hystrix_Prime) | 冰镖 | 副武器 | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪猪 Prime](https://wfsim.app/weapons/Hystrix_Prime) | 火镖 | 副武器 | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪猪 Prime](https://wfsim.app/weapons/Hystrix_Prime) | 电镖 | 副武器 | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [赤毒·布拉玛](https://wfsim.app/weapons/Kuva_Bramma) | — | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [赤毒·怒雷](https://wfsim.app/weapons/Kuva_Ayanga) | — | 重型枪械 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [赤毒·沙皇](https://wfsim.app/weapons/Kuva_Zarr) | 普通 | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [赤毒·沙皇](https://wfsim.app/weapons/Kuva_Zarr) | 次要 | 主武器 | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [赤毒·预言者](https://wfsim.app/weapons/Kuva_Seer) | — | 副武器 | 20% / 52% / 28% | 33.3% / 33.3% / 33.3% |
| [赤毒·龙骑兵](https://wfsim.app/weapons/Kuva_Drakgoon) | — | 主武器 | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [赫尔斯壮](https://wfsim.app/weapons/Helstrum) | — | 同伴武器 | 55% / 45% / 0% | 33.3% / 33.3% / 33.3% |
| [迅发电浆炮](https://wfsim.app/weapons/Acceltra) | — | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [迅发电浆炮 Prime](https://wfsim.app/weapons/Acceltra_Prime) | — | 主武器 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [追击者](https://wfsim.app/weapons/Sepulcrum) | 普通 | 副武器 | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [追击者](https://wfsim.app/weapons/Sepulcrum) | 次要 | 副武器 | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [送葬者](https://wfsim.app/weapons/Cortege) | 次要 | 重型枪械 | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [遂心](https://wfsim.app/weapons/Cinta) | — | 主武器 | 0% / 80% / 20% | 33.3% / 33.3% / 33.3% |
| [重力奇点拟成枪](https://wfsim.app/weapons/Simulor) | — | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [量子切割器](https://wfsim.app/weapons/Quanta) | 次要 | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [量子切割器·破坏者](https://wfsim.app/weapons/Quanta_Vandal) | 次要 | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [钢刃步枪](https://wfsim.app/weapons/Stahlta) | 普通 | 主武器 | 14% / 32% / 54% | 33.3% / 33.3% / 33.3% |
| [钢刃步枪](https://wfsim.app/weapons/Stahlta) | 蓄力 | 主武器 | 20% / 30% / 50% | 33.3% / 33.3% / 33.3% |
| [铁晶磁轨炮](https://wfsim.app/weapons/Ferrox) | 次要 | 主武器 | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [锡斯特](https://wfsim.app/weapons/Cestra) | 普通 | 副武器 | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [锡斯特](https://wfsim.app/weapons/Cestra) | 灵化 | 副武器 | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [锡斯特双枪](https://wfsim.app/weapons/Dual_Cestra) | — | 副武器 | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [镰刃刺](https://wfsim.app/weapons/Scyotid) | 半自动 | 副武器 | 0% / 20% / 0% | 33.3% / 33.3% / 33.3% |
| [阿克里德](https://wfsim.app/weapons/Acrid) | — | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [附肢寄生者](https://wfsim.app/weapons/Paracyst) | — | 主武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [雷克斯](https://wfsim.app/weapons/Lex) | 灵化 | 副武器 | 30% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [雷克斯 Prime](https://wfsim.app/weapons/Lex_Prime) | 灵化 | 副武器 | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [雷爆信镖](https://wfsim.app/weapons/Castanas) | — | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [静电能量导引枪](https://wfsim.app/weapons/Staticor) | — | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [风鸣](https://wfsim.app/weapons/Aeolak) | 普通 | 主武器 | 25% / 38.3% / 28.3% | 33.3% / 33.3% / 33.3% |
| [飞扬](https://wfsim.app/weapons/Hikou) | — | 副武器 | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [飞扬 Prime](https://wfsim.app/weapons/Hikou_Prime) | — | 副武器 | 10% / 85% / 5% | 33.3% / 33.3% / 33.3% |
| [驱魔之刃](https://wfsim.app/weapons/Xoris) | 投掷 | 近战 | 20% / 34% / 46% | 33.3% / 33.3% / 33.3% |
| [骇敌榴弹](https://wfsim.app/weapons/Aegrit) | — | 副武器 | 50% / 20% / 30% | 33.3% / 33.3% / 33.3% |
| [魔典](https://wfsim.app/weapons/Grimoire) | 普通 | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [鹰爪](https://wfsim.app/weapons/Talons) | — | 副武器 | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [齐射玻刃](https://wfsim.app/weapons/Fusilai) | 半自动 | 副武器 | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [齐射玻刃](https://wfsim.app/weapons/Fusilai) | 普通 | 副武器 | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [龙骑兵](https://wfsim.app/weapons/Drakgoon) | — | 主武器 | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |

