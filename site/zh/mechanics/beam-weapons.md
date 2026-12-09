> 出处：WFSim 机制百科 | 原文：https://wfsim.app/zh/mechanics/beam-weapons | Simulator: https://wfsim.app/zh/mechanics/beam-weapons#beam-calculator | 更新：2026-12-08 | English：https://wfsim.app/mechanics/beam-weapons | 引用说明：https://wfsim.app/zh/reuse

# 射线武器

- **触发方式**: **持续**（Held）——按住开火每 `1 ÷ 射速` 秒结算 1 跳伤害
- **弹药消耗**: 常规 **0.5 发/跳** · 灵化充能槽与少数射线为 **1.0 发/跳**
- **预热曲线**: 从下限（通常 **20%**）线性爬升 **0.6 秒**，停火保持 **0.8 秒**，随后 **1.2 秒**衰减回冷态
- **多重规则**: 同目标多束射线合并为 **1 跳**：直伤 `× M`、触发 `× M`、暴击 **1×** → **持续异常按 `M²` 缩放**
- **穿透门控**: 凡末端带伤害半径（`半径 > 0`）的射线，穿透深度硬锁为 **0**
- **爆头边界**: 仅主射线直击与穿透命中可爆头（球体边缘、连锁、自瞄光束、触须均锁躯干）


> [!TLDR] 核心结论速览——改变射线配装的 5 条铁律
> * **多重射击对持续异常是平方级收益（`M²`）**：射线会把命中同一目标的多束射线合并为 1 跳，同时把触发层数乘以 `M`、单层异常基底也乘以 `M`。对火焰、毒素、电击、毒气、切割来说，**3× 多重等于 9× 持续异常 DPS**（普通步枪的 3 倍）。
> * **第 1 跳伤害并不是固定 20%**：首跳出伤前，预热时钟会先推进 `1 ÷ 射速` 秒；射速越高首跳百分比越低只是因为第 1 跳更早打出来，且预热中途挂上的每一层 DoT 都会**永久快照锁定**当时的低倍率。
> * **短换弹完全不掉预热**：停火后每个目标都会原地保持 100% 预热 **0.8 秒**。**[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（换弹 0.5 秒）续火无缝保持满伤；**[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**（换弹 2.0 秒）则会彻底跌回冷态。
> * **带末端球体的射线千万别堆穿透**：凡 `半径 > 0` 的射线——包括 **[托里德](https://wfsim.app/weapons/Torid)**（灵化）、**[伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[异化者](https://wfsim.app/weapons/Catabolyst)**——穿透深度都会被底层锁死为 **0**。穿透留给 `半径 = 0` 的连锁射线（**[安培克斯](https://wfsim.app/weapons/Amprex)**、**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**、**[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**、**[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)**、**[翠雀](https://wfsim.app/weapons/Larkspur)**）。
> * **射线长度与爆炸范围都不加连锁距离**：**凶恶延伸** / **毁灭扩展**只加主射线（及**[视使之触](https://wfsim.app/weapons/Ocucor)**触须）长度；**烈焰风暴**只扩大末端球体半径，两者都**不延长连锁跳跃距离**。

## 核心公式与常量速查

| 机制项 | 公式 / 常量 | 适用范围与特例 |
| --- | --- | --- |
| **跳频与耗弹** | `每秒跳数 = 面板射速` · 常规 `0.5 发/跳` | 全灵化射线槽、普通**[伊格尼斯](https://wfsim.app/weapons/Ignis)**、**[原子矿融炮](https://wfsim.app/weapons/Atomos)**、普通**[努寇微波枪](https://wfsim.app/weapons/Nukor)**、**[冰凇](https://wfsim.app/weapons/Verglas)**、**[巴什穆](https://wfsim.app/weapons/Basmu)** / **[阿索代](https://wfsim.app/weapons/Athodai)**次要为 `1.0 发/跳` |
| **第 `k` 跳预热倍率** | `R(k) = Floor + (1 - Floor) × min(1, k ÷ (射速 × T_rise))` | 默认 `Floor = 0.20`、`T_rise = 0.6 秒`；`Floor = 1.0` 无预热（**[盗贼](https://wfsim.app/weapons/Furis)**灵化、**[虫置（副手）](https://wfsim.app/weapons/vermisplicer_secondary)**、**[赘骨](https://wfsim.app/weapons/Onos)**灵化） |
| **停火保持与衰减** | 停火保持 `0.8 秒` → 用 `1.2 秒` 线性衰减归零（共 `2.0 秒`） | 一怪一表独立计时；衰减中途续火触发半热重启 |
| **多重合并与 DoT** | 直伤 `× M` · 触发 `× M` · 暴击 `1×` → **DoT `× M²`** | **[幻离子](https://wfsim.app/weapons/Phantasma)** / **[噬菌者](https://wfsim.app/weapons/Phage)**中心 1 束不吃多重：`1 + (B - 1) × (1 + MS)` |
| **穿透门控** | `半径 > 0` ⇒ 穿透深度锁死为 `0` | 无限穿人（**[伊格尼斯](https://wfsim.app/weapons/Ignis)**、**[幻离子](https://wfsim.app/weapons/Phantasma)**、**[送葬者](https://wfsim.app/weapons/Cortege)**、**[赘骨](https://wfsim.app/weapons/Onos)**、**[阿索代](https://wfsim.app/weapons/Athodai)**次要）是另一条独立开关 |

---

## 一、射线武器单跳怎么结算

**射线武器**（持续触发）不会逐发发射子弹，而是在按住开火时每 `1 ÷ 射速` 秒结算 1 次伤害跳，并把同跳内命中同一目标的所有多重光束合并计算。

```text
Hold Trigger (1 tick every 1/FR s)
  -> Advance target ramp clock (+1/FR s), roll integer multishot M
  -> Merge M beams into 1 tick:
       * Direct damage  x M x Ramp
       * Status chance  x M  (can proc >1 stack/tick)
       * Crit chance    x 1  (single crit roll for the tick)
       * DoT base       x M x Ramp  --> Expected DoT scales as M^2
```

### 射速与弹药消耗

* **每秒伤害跳数**等于面板**射速**。
* **满弹匣总跳数** = `弹匣容量 ÷ 每跳弹耗`（常规 `0.5`，特例 `1.0`）。
* **扩散命中零额外耗弹**：连锁跳跃、末端球体与自瞄副光束均**不消耗额外弹药**。
* **`1.0 发/跳` 特例**：普通**[伊格尼斯](https://wfsim.app/weapons/Ignis)**（**[伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)**为 `0.5`）、**[原子矿融炮](https://wfsim.app/weapons/Atomos)**、普通**[努寇微波枪](https://wfsim.app/weapons/Nukor)**、**[巴什穆](https://wfsim.app/weapons/Basmu)**（次要）、**[阿索代](https://wfsim.app/weapons/Athodai) / [阿索代 Prime](https://wfsim.app/weapons/Athodai_Prime)**（次要）、守护**[冰凇](https://wfsim.app/weapons/Verglas) / [冰凇 Prime](https://wfsim.app/weapons/Verglas_Prime)**，以及**全部灵化射线充能槽**。

#### 手算例：弹匣与灵化槽持续射击时长

* **[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**（`0.5 发/跳`）：`90` 弹匣 ÷ `0.5` = `180` 跳 ÷ `12` 射速 = **`15.0 秒`**。
* **[冰凇 Prime](https://wfsim.app/weapons/Verglas_Prime)**（`1.0 发/跳`）：`80` 弹匣 ÷ `12` 射速 = **`6.67 秒`**（不是 `13.33 秒`）。
* **[托里德](https://wfsim.app/weapons/Torid)**（灵化，`1.0 充能/跳`）：`170` 充能 ÷ `8` 射速 = **`21.25 秒`**。灵化充能槽不吃弹匣容量与弹药效率（如**主要·关键**的弹药效率不生效，但其触发几率加成仍生效）。


### 多重合并与持续异常 `M²` 平方级缩放

普通步枪 `3.0` 多重会打出 3 颗独立子弹；射线武器命中同一目标时，抽取出的整数多重 `M`（如 `2.8` 多重按 20% 抽 `M = 2`、80% 抽 `M = 3`）会**合并为单次伤害跳**：

| 单目标结算项 | 普通步枪（`M` 发弹片） | 射线武器（1 次合并跳） |
| --- | :---: | :---: |
| **直击总伤** | `M` 发 × `1×` 伤害 = **`M×`** | `1` 跳 × `M×` 伤害 = **`M×`** |
| **异常触发期望** | `M` 次判定 × `SC` = **`M×`** | `1` 跳 × `(M × SC)` = **`M×`**（超过 100% 单跳多触发） |
| **单层 DoT 基底** | 单发 `1×` 基伤 | **`M×` 合并基伤** |
| **持续异常总 DPS（火/毒/电/毒气/切割）** | **`M×`** | **`M²`**（触发 `× M` × 基底 `× M`） |
| **暴击判定** | `M` 次独立判定 | 整跳仅 **1 次判定**（期望相同，波动略大） |

**两条关键多重特例：**
1. **中心主射线霰弹（**[幻离子](https://wfsim.app/weapons/Phantasma) / [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[噬菌者](https://wfsim.app/weapons/Phage)**）**：多重加成**只缩放外圈射线**，中心 1 束固定不变：
   ```text
   实际射线束数 = (基础束数 - 1) × (1 + 多重加成) + 1
   ```
2. **末端球体边缘不吃多重**：主射线直击、穿透直击、直击发起的连锁、**[野猪](https://wfsim.app/weapons/Boar)**灵化自瞄光束及连锁、**[视使之触](https://wfsim.app/weapons/Ocucor)**触须均吃多重；被末端**伤害球体（`半径 > 0`）**边缘波及的非直击目标，以及从球体边缘发出的连锁均**不吃多重（仅 `1×`）**。

> [!BUILD]
> 对任意依靠持续异常输出的射线武器，多重射击都是第一优先级属性（`M²` 平方收益）。即便在**[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**上，`+120%` 多重把总束数从 `6` 翻倍到 `12`（`2×`），满预热挂火总 DPS 依然直接翻 **4 倍**。

#### 手算验证：M² 叠火、猎人战备期望与中心主射线公式

**1. 步枪 vs 射线火焰 DoT（`100` 基伤、`+100%` 火焰、`30%` 触发、`M = 3`）**
* **普通步枪**：`3 × 30% = 0.9` 层 × 单跳 `100`（`100 × 0.5 × 2.0`）= 期望 **`90`**（`3×`）。
* **射线武器**：合并触发 `90%`（`0.9` 层）× 合并单跳 `300`（`300 × 0.5 × 2.0`）= 期望 **`270`**（**`9×`，普通步枪的 3 倍**）。

**2. 强制触发 Mod（猎人战备 / 内部出血，100% 暴击、`M = 3`、`30%` 切割）**
* **普通步枪**：`3` 发各滚 `30%` → `0.9` 层 × `100` 基伤 = **`90`**。
* **射线武器**：`1` 跳滚一次 `30%` → `0.3` 层 × `300` 合并基伤 = **`90`**。
* 长期期望 DPS **完全一致**，射线只是把切割浓缩成更少但单跳 3 倍大的流血。

**3. 中心主射线在 `+120%` 多重（`2.2×`）下的束数**
* **[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（5 外圈 + 1 中心）：`5 × 2.2 + 1 =` **`12.0` 束**（不是 `13.2`）。
* **[噬菌者](https://wfsim.app/weapons/Phage)**（6 外圈 + 1 中心）：`6 × 2.2 + 1 =` **`14.2` 束**（不是 `15.4`）。


### 单跳直伤与 DoT 完整公式

```text
合并直伤   = 单束面板伤害 × M × 预热倍率 × 暴击倍率 × 部位倍率 × 派系歧视 × 终伤 × 护甲抗性

单层 DoT  = 单束修正基伤 × M × 预热倍率 × 暴击倍率 × 部位倍率 × 派系歧视
           × 异常系数 × (1 + 对应元素%) × 派系歧视 × (1 + 异常伤害%)
```

| 符号 | 含义 |
| --- | --- |
| `单束修正基伤` | 武器基础伤害 × 基伤乘区（不含元素 Mod 伤害） |
| `M` | 本跳抽取的整数多重 |
| `预热倍率` | 目标当前预热倍率（`Floor` 至 `1.0`），挂上 DoT 时**永久快照锁定** |
| `暴击倍率` | `1 + 暴击等级 × (暴伤 - 1)`（爆头暴击时暴伤翻倍：`1 + k × (2×CD - 1)`） |
| `异常系数` | 切割 `0.35` · 火焰 / 毒素 / 电击 / 毒气 `0.50`（切割无视元素 Mod，对应元素项为 `1`） |
| `派系歧视` | `1 + 歧视卡 + 战吼`——在持续异常上**双吃（`F²`）** |

---

## 二、射线伤害预热（爬坡）生命周期

射线预热不是简单的“从 20% 涨到 100%”，而是一套**按每个目标独立运行的 5 阶段状态机**：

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


### 阶段 1：首跳为何随射速变化（预推进机制）

射线接触全新目标时，首跳等待 `1 ÷ 射速` 秒，并且引擎会**在结算第 1 跳之前先把预热时钟推进 `1 ÷ 射速` 秒**，再读取倍率：

```text
第 k 跳预热进度 = min(1, k ÷ (射速 × T_rise))
第 k 跳预热倍率 = Floor + (1 - Floor) × min(1, k ÷ (射速 × T_rise))
```

射速越高，首跳百分比越低只是因为第 1 跳**更早出伤**（`0.066 秒` 对比 `0.156 秒`）。在整个 `0.6 秒` 预热窗口内，高射速打出的总跳数与累计伤害依然远高于低射速。

#### 手算例：托里德灵化与幻离子 Prime 在不同射速下的首跳倍率

**[托里德](https://wfsim.app/weapons/Torid)（灵化形态）**（`Floor = 20%`、`T_rise = 0.6 秒`）：
* **`6.4` 射速**（间隔 `0.156 秒`）：推进 `26.04%` → 首跳 **`40.8%`**。
* **`8.0` 射速**（基础，`0.125 秒`）：第 1 跳 **`36.7%`** → 第 2 跳 **`53.3%`** → 第 3 跳 **`70.0%`** → 第 4 跳 **`86.7%`** → 第 5 跳（`0.625 秒`）**`100.0%`**。
* **`15.2` 射速**（`+90%` 射速，`0.066 秒`）：推进 `10.96%` → 首跳 **`28.8%`**（第 10 跳即 `0.658 秒` 满伤）。

**[幻离子](https://wfsim.app/weapons/Phantasma) / [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（真实下限 **`2%`**，`T_rise = 0.6 秒`）：
* 基础 **`12` 射速**：`1 ÷ 7.2 = 13.89%` → 首跳 `2% + 98% × 13.89% =` **`15.61%`**（这也是常规“约 15% 起步”的由来）。
* 堆到 **`24` 射速**：推进减半为 `6.94%` → 首跳降至 **`8.81%`**。


### 阶段 2：持续异常“快照锁定”

预热期间挂上的每一层火焰、毒素、电击、毒气或切割，都会**永久快照锁定当跳的预热倍率**——后续射线爬到 100% 满伤时，旧层数的低基底不会被补满。

#### 手算例：幻离子 Prime 跨预热期叠火（12 射速、2% 下限、总基伤 90、+90% 火焰）

* 第 1 跳（`0.083 秒`，**`15.6%`**）→ 挂火基底 `14.05`
* 第 2 跳（`0.167 秒`，**`29.2%`**）→ 挂火基底 `26.30`
* 第 4 跳（`0.333 秒`，**`56.4%`**）→ 挂火基底 `50.80`
* 第 7 跳（`0.583 秒`，**`97.3%`**）→ 挂火基底 `87.55`
* 第 8 跳起（`0.667 秒`，**`100.0%`**）→ 挂火基底 `90.00`

结果：从冷态起手叠出前 10 层火时，总火跳只有 **`669–690`**（远低于满预热 10 层的 `855`）；满预热后再叠接下来的 10 层火，总火跳精准增加 **`+855`**（`687 → 1,542`）。


### 阶段 3 与阶段 4：停火保持、线性衰减与半热重启

离开目标或停火（走位、换弹）时，预热进度按**停火空闲时间 `idle`** 分段结算：

```text
idle = 本次命中时刻 - 上次命中时刻 - (1 ÷ 射速)

若 idle ≤ 冷却延迟（默认 0.8 秒）：
    进度 100% 原地保持（零衰减）

若 idle > 冷却延迟：
    衰减总时长 = T_rise × 冷却除数（默认 0.6 × 2 = 1.2 秒；含延迟共 2.0 秒归零）
    衰减后进度 = max(0, 原进度 - (idle - 冷却延迟) ÷ 衰减总时长)
```

衰减中途续火会触发**半热重启**（在残余进度上直接 `+1 ÷ (射速 × T_rise)`）：
* **[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)（换弹 `0.5 秒`）**：`idle ≈ 0.5 秒 ≤ 0.8 秒` → **换弹后首跳延续 100% 满预热**。
* **[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)（换弹 `2.0 秒`）**：`idle ≈ 2.0 秒` 耗尽延迟与衰减 → **换弹后彻底回落至冷态 `31.1%`**。

### 阶段 5：多敌人独立计时与并发连锁去重

1. **一怪一表**：绝大多数射线为每名敌人维护独立预热时钟（极少数如**[泰瑟步枪](https://wfsim.app/weapons/Tazicor)**、**[猎豹](https://wfsim.app/weapons/Panthera)**次要为全光束共用）。
2. **主射线、球体、穿透、连锁共用该目标的同一张表**：任意扩散部分命中怪 X，推进的都是怪 X 的时钟。
3. **同跳多连锁并发命中只推进 1 次**：即使 3 条不同起点的连锁同跳劈中怪 B，也只推进 1 次 `1 ÷ 射速`，绝不 3 倍加速。
4. **目标死亡即刻销毁旧表**：新刷出的敌人从 `进度 = 0` 冷态起步。

#### 实战推演：托里德灵化 4 怪时间轴（半热重启 vs 冷态归零）

**设定**：**[托里德](https://wfsim.app/weapons/Torid)（灵化）** 基础 `8` 射速（`0.125 秒/跳`，每跳 `+20.83%` 进度），`20%` 下限，`0.6 秒` 预热，`0.8 秒` 保持，`1.2 秒` 衰减。
**站位**：**怪 A**（主直击）· **怪 B**（距 A `2 米`，球体 + A 的 `75%` 连锁双命中）· **怪 C**（距 A `5 米`，受 B 的 `75%` 连锁）· **怪 D**（起初 `12 米` 外，`t = 0.750 秒` 走入 B 的 `56.25%` 二跳链距）。

| 时刻与战场事件 | 怪 A（主直击） | 怪 B（球体 + 连锁双命中） | 怪 C（75% 连锁） | 怪 D（迟到入场） |
| --- | --- | --- | --- | --- |
| **`0.125 s`（第 1 跳）** 瞄准怪 A 开火 | 进度 `20.8%` → **36.7%** | 双命中**仅推进 1 次** → **36.7%**（连锁 `27.5%`） | 进度 `20.8%` → **36.7%**（`27.5%`） | 未命中 |
| **`0.625 s`（第 5 跳）** 持续开火 | **100.0%** | **100.0%** | **100.0%** | 未命中 |
| **`0.750 s`（第 6 跳）** A 阵亡切 B；D 入场 | **已阵亡**（新怪冷态重开） | 切为主目标；**延续 100.0%** | 延续 **100.0%**（`75.0%`） | 独立冷态起表 → **36.7%**（`20.6%`） |
| **`1.250 s`（短停火 `0.5 s`）** `idle = 0.375 s ≤ 0.8 s` | — | **零衰减 → 100.0%** | **零衰减 → 100.0%** | 零衰减 → `41.7%` → **53.3%** |
| **`2.750 s`（长停火 `1.5 s`）** 全体衰减 `-47.9%` | — | `52.1% + 20.8%` → **半热 78.3%** | **半热 78.3%** | `0% + 20.8%` → **冷态 36.7%** |

经历同样一次 `1.5 秒` 停火，原本满预热的怪 B、C 仅回落至 **78.3%**（2 跳回满），而只叠了 2 跳的怪 D 直接**彻底归零跌回 36.7%**。


### 各武器预热下限分档

| 底层下限 | 代表武器 | 特殊曲线参数（默认 `0.6s` 预热 / `0.8s` 保持 / `1.2s` 衰减） |
| :---: | --- | --- |
| **100%（无预热）** | **[盗贼](https://wfsim.app/weapons/Furis) / [MK1-盗贼](https://wfsim.app/weapons/MK1-Furis)（灵化）**、**[虫置（副手）](https://wfsim.app/weapons/vermisplicer_secondary)**、**[赘骨](https://wfsim.app/weapons/Onos)（灵化）** | 第 1 跳即 100% 全额伤害 |
| **2%** | **[幻离子](https://wfsim.app/weapons/Phantasma) / [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)** | 基础 `12` 射速首跳 **15.6%** · `24` 射速首跳 **8.8%** |
| **10%** | **[猎豹](https://wfsim.app/weapons/Panthera) / [猎豹 Prime](https://wfsim.app/weapons/Panthera_Prime)（次要锯片）** | `0.8s` 预热、`0s` 冷却延迟、光束共用计时 |
| **20%** | **[托里德](https://wfsim.app/weapons/Torid)（灵化）**、**[野猪](https://wfsim.app/weapons/Boar)（灵化）**、**[安培克斯](https://wfsim.app/weapons/Amprex)**、**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**、**[努寇微波枪](https://wfsim.app/weapons/Nukor)**、**[光谱切割器](https://wfsim.app/weapons/Spectra) / 破坏者**、**[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**、**[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)**、**[伊格尼斯](https://wfsim.app/weapons/Ignis) / 亡魂**、**[视使之触](https://wfsim.app/weapons/Ocucor)**、**[阿索代](https://wfsim.app/weapons/Athodai) / Prime（次要）**、**[翠雀](https://wfsim.app/weapons/Larkspur) / Prime**、**[冰凇](https://wfsim.app/weapons/Verglas) / Prime** | **[巴什穆](https://wfsim.app/weapons/Basmu)**次要为 `0.5s` 预热（`1.0s` 衰减）；**[泰瑟步枪](https://wfsim.app/weapons/Tazicor)**为光束共用计时 |
| **30%** | **[安柏勒斯](https://wfsim.app/weapons/Embolist)** | 常规 `0.6s` 曲线 |
| **40%** | **恩考斯** | 常规 `0.6s` 曲线 |
| **50%** | **[信条·量子切割器](https://wfsim.app/weapons/Tenet_Quanta)** | **`1.0s` 预热**、**`2.0s` 保持**、**`2.0s` 衰减** |
| **60% / 80%** | **[导热聚焦枪](https://wfsim.app/weapons/Convectrix)**（主射 `60%` / 次要 `80%`） | 常规 `0.6s` 曲线 |
| **70%** | **[噬菌者](https://wfsim.app/weapons/Phage)** | 带预热射线中的最高下限 |

> [!BUILD]
> 面对 1–2 跳即死的脆皮怪海时，低起始下限的射线大部分时间都在吃预热折扣——这也是为什么无预热的**[盗贼](https://wfsim.app/weapons/Furis)（灵化）**和换弹 `0.5 秒` 无缝保满预热的**[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)** 实战体感远超纸面面板。

---

## 三、射程、穿透门控与连锁寻路

### 射程硬截止与极少数衰减特例
* 绝大多数射线在最大射程内保持 **100% 伤害**，超出即断崖归 **0**。
* **带距离衰减的特例**：**[盗贼](https://wfsim.app/weapons/Furis)（灵化）**（`10–16 米` 线性衰减）、**[异化者](https://wfsim.app/weapons/Catabolyst) / [终幕·异化者](https://wfsim.app/weapons/Coda_Catabolyst)**（`9–19 米` 衰减至约 `2%`）。
* **凶恶延伸 / 毁灭扩展**只延长主射线（及**[视使之触](https://wfsim.app/weapons/Ocucor)**触须）长度，**绝不延长连锁跳跃距离**。

### 两条互不相同的穿透机制

| 穿透机制 | 底层行为 | 涉及武器 |
| --- | --- | --- |
| **末端半径门控（`半径 > 0`）** | 穿透深度强行锁死为 **`0`**，同时覆盖自带穿透与 Mod 穿透。 | **[托里德](https://wfsim.app/weapons/Torid)（灵化）**、**[伊格尼斯](https://wfsim.app/weapons/Ignis) / 亡魂**、**[冷冻光束步枪](https://wfsim.app/weapons/Glaxion) 破坏者**、**[凝目（主手）](https://wfsim.app/weapons/gaze_primary)**、**[异化者](https://wfsim.app/weapons/Catabolyst) / 终幕**、**[安柏勒斯](https://wfsim.app/weapons/Embolist)**、**[送葬者](https://wfsim.app/weapons/Cortege)**。（**[野猪](https://wfsim.app/weapons/Boar)灵化**同样屏蔽穿透。） |
| **天生无限穿人开关** | 独立的敌人碰撞忽略标记，不消耗穿透深度（仍会被墙体挡住，除非 `半径 = 0` 且自带地形穿透）。 | **[伊格尼斯](https://wfsim.app/weapons/Ignis) / 亡魂**、**[送葬者](https://wfsim.app/weapons/Cortege)**、**[幻离子](https://wfsim.app/weapons/Phantasma) / Prime**、**[赘骨](https://wfsim.app/weapons/Onos)（灵化）**、**[阿索代](https://wfsim.app/weapons/Athodai) / Prime（次要）**（含 `2 米` 地形穿透）。 |
| **穿透多起点连锁（`半径 = 0`）** | 人形躯干厚约 `0.5 米`。每穿透一名敌人都会计为**直击（吃多重、可爆头）**并**独立发射一整套连锁**。 | **[安培克斯](https://wfsim.app/weapons/Amprex)**、**[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**、**[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)**、**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**、**[翠雀](https://wfsim.app/weapons/Larkspur) / Prime**。 |

### 爆头边界
**仅主射线直击（含穿透后排）可爆头**（**[阿索代](https://wfsim.app/weapons/Athodai) / Prime 次要**锁死 `1×`）；末端球体、连锁、自瞄副光束与触须均锁死躯干。

### 连锁寻路 4 条规则
1. **无视地形与视线遮挡**：仅按敌人间 3D 距离校验链距。
2. **优先未受击新目标，其次最近**：同跳多起点并发连锁时，优先挑本跳尚未被任意连锁击中的最近敌人；范围内无新目标时才允许重劈已受击目标。
3. **单条连锁绝不回头**：同一目标同跳重复吃链，必然来自**不同起点**。
4. **站位固定时路径完全确定**。

> [!BUILD]
> 切勿给**[托里德](https://wfsim.app/weapons/Torid)（灵化）**、**[野猪](https://wfsim.app/weapons/Boar)（灵化）**或**[伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)**插穿透卡——零连锁收益；反过来，给**[安培克斯](https://wfsim.app/weapons/Amprex)**、**[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**、**[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)**或**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**配 **`+2.2 米` 穿透**，排成一列 3 怪时总群体伤害可直接翻 3 倍。

---

## 四、射线武器 6 大机械分类

| 分类 | 群体扩散形态 | 扩散吃多重？ | 可爆头？ | 穿透 Mod 有效？ | 代表武器 |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · 单体直击 / 宽光束** | 单主光束（部分宽扫或无限穿人） | 仅主束 | 仅主束 | 是 | **[盗贼](https://wfsim.app/weapons/Furis)（灵化）**、**[突触生化枪](https://wfsim.app/weapons/Synapse)**、**[冰凇 Prime](https://wfsim.app/weapons/Verglas_Prime)**、**[阿索代 Prime](https://wfsim.app/weapons/Athodai_Prime)（次要）** |
| **2 · 天生多光束合并** | `2–7` 束合并打同目标 | 2A 全吃 / 2B 仅外圈 | 仅主束 | 是 | **[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[噬菌者](https://wfsim.app/weapons/Phage)**、**[导热聚焦枪](https://wfsim.app/weapons/Convectrix)**、**[信条·量子切割器](https://wfsim.app/weapons/Tenet_Quanta)**、**[虫置（副手）](https://wfsim.app/weapons/vermisplicer_secondary)** |
| **3 · 末端伤害球体** | 命中点生成 `半径 > 0` 球体 | **否**（球缘 `1×`） | 仅主束 | **否**（锁 `0`） | **[伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[冷冻光束步枪](https://wfsim.app/weapons/Glaxion) 破坏者**、**[凝目（主手）](https://wfsim.app/weapons/gaze_primary)**、**[异化者](https://wfsim.app/weapons/Catabolyst)**、**[安柏勒斯](https://wfsim.app/weapons/Embolist)** |
| **4 · 常规连锁** | 累乘（4A）/ 固定比（4B）/ 扇形分叉（4C） | **是**（直击起点） | 仅主束 | **是** | **[安培克斯](https://wfsim.app/weapons/Amprex)**、**[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**、**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**、**[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)**、**[翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)**、**[虫置（主手）](https://wfsim.app/weapons/vermisplicer_primary)** |
| **5 · 混合多起点连锁** | 球体多起点（5A）或自瞄多光束（5B） | 直击/自瞄 **是** · 球缘 **否** | 仅准星主目标 | **否** | **[托里德](https://wfsim.app/weapons/Torid)（灵化）**、**[野猪 Prime](https://wfsim.app/weapons/Boar_Prime)（灵化）** |
| **6 · 击杀触须独立射线** | 击杀生成 `100%` 独立能量触须 | **是** | 仅主束 | 是 | **[视使之触](https://wfsim.app/weapons/Ocucor)** |

### 类型 1：单体直击与宽光束
* **主武器**：**[突触生化枪](https://wfsim.app/weapons/Synapse) / [终幕·突触生化枪](https://wfsim.app/weapons/Coda_Synapse)**、**通量射线步枪**、普通**[冷冻光束步枪](https://wfsim.app/weapons/Glaxion)**、**恩考斯**
* **副武器**：**[盗贼](https://wfsim.app/weapons/Furis) / [MK1-盗贼](https://wfsim.app/weapons/MK1-Furis)（灵化）**（[盗贼](https://wfsim.app/weapons/Furis) `0.48 米` 宽扫、MK1 细线 + `10–16 米` 衰减、**无预热**）、**[阿索代](https://wfsim.app/weapons/Athodai) / [阿索代 Prime](https://wfsim.app/weapons/Athodai_Prime)（次要）**（`1.6 / 4.0 米` 宽倾泻 + `2 米` 地形穿透 + 无限穿人、`1×` 爆头）、**[咖玛腕甲枪](https://wfsim.app/weapons/Gammacor) / [枢议·咖玛腕甲枪](https://wfsim.app/weapons/Synoid_Gammacor)**、**[光谱切割器](https://wfsim.app/weapons/Spectra) / 破坏者**、普通**[循环离子枪](https://wfsim.app/weapons/Cycron)**、普通**[努寇微波枪](https://wfsim.app/weapons/Nukor)**
* **守护 / 重枪**：**[冰凇](https://wfsim.app/weapons/Verglas) / [冰凇 Prime](https://wfsim.app/weapons/Verglas_Prime)**、**[阿塔克斯](https://wfsim.app/weapons/Artax)**、**[送葬者](https://wfsim.app/weapons/Cortege)**（无限穿人）

### 类型 2：天生多光束合并射线
* **2A · 全光束吃多重**：**[量子切割器](https://wfsim.app/weapons/Quanta) / 破坏者 / [信条·量子切割器](https://wfsim.app/weapons/Tenet_Quanta)**（`2` 束、`50 米` 最长常规射程）、**[导热聚焦枪](https://wfsim.app/weapons/Convectrix)**（`2` 束高切割、`60% / 80%` 下限、`45%` 触发）、**[虫置（副手组装枪）](https://wfsim.app/weapons/vermisplicer_secondary)**（`5` 条自寻触须、`1 米` 穿透、**无预热**；基础触发由 5 条触须均分，如 `39% → 每条 7.8%`，配装多重不再稀释单条触发）。
* **2B · 中心主射线特例**：**[幻离子](https://wfsim.app/weapons/Phantasma) / [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（`5` 外圈 + `1` 中心 = `6` 束、无限穿人、`2%` 下限）、**[噬菌者](https://wfsim.app/weapons/Phage)**（`6` 外圈 + `1` 中心 = `7` 束、天生病毒、`70%` 下限）。

### 类型 3：末端伤害球体射线
在命中点（或最大射程）生成 `半径 > 0` 球形伤害区：非独立爆炸、无衰减、直击目标仅吃 1 次；球体边缘**不吃多重且不能爆头**；穿透锁死 **`0`**；吃**烈焰风暴 / 烈焰风暴 Prime**，**主要·压缩 0% 生效**。
* **代表**：**[伊格尼斯](https://wfsim.app/weapons/Ignis) / [伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)**（`3.0 米` 球体 + 无限穿人）、**[冷冻光束步枪](https://wfsim.app/weapons/Glaxion) 破坏者**（`2.0 米`）、**[凝目（主手）](https://wfsim.app/weapons/gaze_primary)**（`3.0 米`）、**[异化者](https://wfsim.app/weapons/Catabolyst) / [终幕·异化者](https://wfsim.app/weapons/Coda_Catabolyst)**（`0.7 米` + 陡衰减 + 换弹榴弹）、**[安柏勒斯](https://wfsim.app/weapons/Embolist)**（`1.0 米`、`30%` 下限）。

### 类型 4：常规连锁射线

| 子类型 | 连锁规则 | 代表武器与精确参数 |
| --- | --- | --- |
| **4A · 累乘递减** | 第 `k` 跳伤害为起点的 `比例^k` | **[安培克斯](https://wfsim.app/weapons/Amprex)**（`3` 跳 / `10 m` / `50%`：`50→25→12.5%`）· **[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**（`3` / `8 m` / `50%`）· **[原子矿融炮](https://wfsim.app/weapons/Atomos)**（`3` / `7 m` / `75%`）· **[翠雀](https://wfsim.app/weapons/Larkspur) / Prime**（地面 `3` / `6 m` / `80%`；空战 `30 m`）· **[凝目（副手）](https://wfsim.app/weapons/gaze_secondary)**（`2` / `5 m` / `20%`，`1 m` 穿透）· **[巴什穆](https://wfsim.app/weapons/Basmu)次要**（`2` 束 + `5` / `7 m` / `50%`）· **[泰瑟步枪](https://wfsim.app/weapons/Tazicor)**（`3` / `5 m`） |
| **4B · 固定比例** | 每跳保持**固定比例**（不累乘） | **[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**（`2` 跳 / `9 m` / 每跳固定 **`50%`**）· **[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)**（`2` 跳 / `8 m` / 每跳固定 **`60%`**，`1 m` 穿透 + 蓄电池） |
| **4C · 扇形分叉** | 不接力，从主目标**同时分叉** | **[虫置（主手组装枪）](https://wfsim.app/weapons/vermisplicer_primary)**（`6 m` 内同时分叉最多 `3` 束，每束固定 **`70%`**） |

### 类型 5：混合多起点连锁射线
* **5A · 末端球体 + 连锁**：**[托里德](https://wfsim.app/weapons/Torid)（灵化）**——`2.3 米` 球体内每名敌人都成为独立 5 跳连锁起点。
* **5B · 自瞄多光束 + 连锁**：**[野猪](https://wfsim.app/weapons/Boar) / [野猪 Prime](https://wfsim.app/weapons/Boar_Prime)（灵化）**——准星 `10°` 内自动锁定最多 **3 名目标**，各连锁 **2 跳**（`10 m`、`80%` 累乘），单跳最多覆盖 **9 怪**。

### 类型 6：击杀生成独立副射线
* **[视使之触](https://wfsim.app/weapons/Ocucor)**：每次有效击杀生成 1 条 **100% 独立触须**（最多 `4` 条，`40°` 索敌 / `60°` 维持，`20 m` 射程，吃**毁灭扩展**与多重、不能爆头；换弹或打空清零）。单体目标下弯向主目标的触须仅为视觉特效（**0 额外伤害、0 额外触发**）。

> [!NOTE] 非典型持续触发武器
> **[赘骨](https://wfsim.app/weapons/Onos)（灵化）**连续发射物理投射物（`5 m` 穿透 + 无限穿人、无预热）；**[猎豹](https://wfsim.app/weapons/Panthera) / [猎豹 Prime](https://wfsim.app/weapons/Panthera_Prime) 次要**为悬停锯片（`10%` 下限、`0.8 s` 预热、共用时钟），均不走常规射线连锁/球体规则。

---

## 五、热门代表武器全景拆解

### 托里德（灵化）——球体多起点与双形态异况反差

* **普通形态（毒榴弹 + 毒云）**：`100` 毒素直击 + `3 m` 毒云（`40` 毒/秒 × `10 s`），多发榴弹**各自独立叠云**。**5 次直击**充满 `170` 灵化槽（每发 `34`，多重弹片计次，毒云不充能，无需爆头）。
* **灵化形态（射线）**：`51` 毒素 · `29%` 暴击 · `3.1×` 暴伤 · `39%` 触发 · `8` 射速 · `1.0` 充能/跳（`21.25 s`）· `37 m` 射程 · `20%` 下限（基础 `8` 射速首跳 **`36.7%`**）· 穿透**禁用**。
* **5 条必知冷知识**：
  1. **枪械异况（GunCO）双形态完全相反**：普通形态（榴弹+毒云）是**独立乘算**且**包含进化 II 白字基伤**；灵化射线是**加算**且**不含进化 II 白字基伤**（实战收益相对面板直接减半）。
  2. **进化 II 肆虐横流**：灵化射线下额外多重按 `1.6×` 缩放（面板 `3.3` 多重 → 有效 `1 + 2.3 × 1.6 = 4.68`，DoT 约 `2.01×`），但每跳消耗约 `3.3` 充能（约 `6.4 s` 打空）。
  3. **穿透被 `2.3 m` 球体门控锁死为 `0`**。
  4. **Mod/赋能限制**：不可装备**凶恶延伸 / 炼狱火束**；**主要·压缩**对普通毒云 `100%` 生效，对灵化射线 **`0%`**。
  5. **弹匣类进化仅作用于普通形态**（如末发 `+3` 多重、进化 III `+9` 弹匣）。

#### 手算验证：托里德 2.3m 球体 × 5 跳连锁几何倍增与异况计算

**1. 球体多起点几何（`7 m`、`75%` 累乘，单起点 6 段合计 `3.288×`）**
按敌人躯干半径 `0.25 m`（球体触达 `= 半径 + 0.25 m`）：
* **单体目标**：恒为 `1` 次命中（**`1.00×`**），范围卡零收益。
* **`3×3` 阵列、`3.0 m` 间距（无范围卡）**：触达 `2.55 m < 3.0 m` → **`1` 起点**（`6` 段，**`3.29×`**）。
* **同阵列插烈焰风暴（`+24%`）/ 烈焰风暴 Prime（`+44%`）**：触达 `3.10 / 3.56 m > 3.0 m` → 框入 **`4` 起点**（`24` 段，**`13.15×`**——精准 **`4.00×`** 收益）。间距 `2.34 m` 时 `+44%` 可达 **`6` 起点**（`36` 段，**`19.73×`**）。
* **多重分化（`3×` 多重）**：仅 1 个直击起点 + 5 跳主链（`6` 段）吃 `3×` 多重（`9×` DoT）；其余 3 个球缘起点 + 15 跳副链（`18` 段）保持 **`1×`**。

**2. 灵化形态加算 GunCO 不含进化 II（`+51` 基伤）**
进化后面板 `102`（`51 + 51`），裸暴击（`3.1×`）= `316`。叠 1 层 `+40%`、目标 1 异常时实测为 **`380`** = `(102 + 51 × 0.4) × 3.1`（不是按 `102` 算的 `443`）。


### 幻离子 Prime——2% 下限、0.5s 保满换弹与中心主射线
* 天生 `6` 束（`5` 外圈 + `1` 中心），单束 `15` 伤（总 `90`），单束 `22.2%` 触发，`12` 射速，`0.5` 弹耗（`11` 弹匣 `1.83 s`），**`0.5 s` 换弹**，无限穿人，**`2%` 下限**。
* 因 `0.5 s ≤ 0.8 s` 冷却延迟，对同一只精英换弹续火**无缝保持 100% 满预热**；仅切新怪时重新从 `15.6%` 起步。

#### 手算例：幻离子 Prime 插 +120% 多重（地狱弹膛）

1. **`12` 射速冷态首跳**：`2% + 98% × (1 ÷ 7.2) =` **`15.61%`** → 带 `+90%` 火焰时首跳挂火仅跳 **`13`**（满预热为 **`85.5`**）。
2. **插 `+120%` 多重**：外圈缩放 `5 × 2.2 + 1 =` **`12.0` 束**（精准 `2×`），单跳触发翻倍至 `266.4%`，满预热单层火翻倍至 `171.0`，满预热叠火总 DPS 精准 **`4.0×`**。


### 赤毒·努寇微波枪 vs 安培克斯——固定比例与穿透多起点
* **[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)（固定比例）**：`2` 跳 / `9 m` / 每跳固定 **`50%`** → 3 怪合计 `100% + 50% + 50% =` **`200%`**（第 2 跳不降为 `25%`），配 `5.0×` 暴伤、`50%` 触发与隐藏永久**微波**异常（计入 GunCO）。
* **[安培克斯](https://wfsim.app/weapons/Amprex)（累乘 + 穿透叠加）**：`3` 跳 / `10 m` / `50%` 累乘 → 单起点 4 怪合计 **`187.5%`**。配 **`+2.2 m` 穿透**贯穿 3 名排成一列的敌人，每人成为独立直击起点 → 合计飙升至 **`562.5%`**（**[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**、**[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)**、**[翠雀](https://wfsim.app/weapons/Larkspur) / Prime** 同理）。

### 野猪 Prime（灵化）vs 视使之触——自瞄多光束与击杀触须

| 对比维度 | [野猪 Prime](https://wfsim.app/weapons/Boar_Prime)（灵化） | [视使之触](https://wfsim.app/weapons/Ocucor) |
| --- | --- | --- |
| **启动条件** | 开火即满状态，无需暖机 | 每次有效击杀生成 `1` 条触须（上限 `4`），换弹/打空清零 |
| **单体目标** | 仅 `1` 条主射线 | 仅 `1` 条主射线（弯向主目标的触须为纯视觉，**0 额外伤害/触发**） |
| **多目标覆盖** | `10°` 锁 `3` 怪各链 `2` 跳（`10 m`、`80%`）→ 最多 **`9` 怪**（峰值 `7.32×`） | 满 `4` 触须同时打 `40°` 内 **`5` 怪**，每条 `100%` 独立（无连锁） |
| **多重与爆头** | 全 `3` 束及连锁吃多重；**仅准星主目标**可爆头 | 全 `4` 触须吃多重、**不能爆头**；主束与任意异常击杀产须，触须直击击杀不产须 |
| **穿透 Mod** | **禁用** | 主射线正常生效 |

### 伊格尼斯·亡魂 vs 虫置（主手 / 副手）
* **[伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)**：`27 m` 全程无限穿人（穿过的目标吃多重）+ `3.0 m` 无衰减球体（触达 `30 m`，球缘不吃多重不爆头）；`3 m` 半径锁死穿透深度为 **`0`**（不能穿墙、穿透卡无效）。
* **[虫置（主手）](https://wfsim.app/weapons/vermisplicer_primary)**（4C 扇形分叉）：`20%` 下限（`0.6 s`）；`6 m` 内同时分叉 `3` 束固定 `70%`。
* **[虫置（副手）](https://wfsim.app/weapons/vermisplicer_secondary)**（2A 多光束）：**无预热（`100%` 下限）**、`5` 条自寻触须 + `1 m` 穿透；基础触发由 5 须均分（`39% → 7.8%`/须，配装多重不稀释）。

---

## 六、主流射线武器核心参数速查表

> [!NOTE]
> **基础首跳**按 `Floor + (1 - Floor) × min(1, 1 ÷ (基础射速 × T_rise))` 得出，会随配装射速动态变化。

| 武器 | 分类 | 基础射速 | 弹耗/跳 | 下限 → 基础首跳 | 扩散机制 | 穿透卡？ | 核心特性 |
| --- | --- | :---: | :---: | :---: | --- | :---: | --- |
| **[托里德](https://wfsim.app/weapons/Torid)（灵化）** | 5A | 8 | 1.0（槽） | 20% → **36.7%** | `2.3 m` 球体；每怪 5 跳连锁（`7 m`、75%） | **否** | 球体吃烈焰风暴；灵化加算 GunCO 不含进化 II |
| **[野猪 Prime](https://wfsim.app/weapons/Boar_Prime)（灵化）** | 5B | 8 | 1.0（槽） | 20% → **36.7%** | `10°` 自瞄 3 怪各 2 跳（`10 m`、80%） | **否** | 3 束及连锁全吃多重；仅准星目标可爆头 |
| **[视使之触](https://wfsim.app/weapons/Ocucor)** | 6 | 12 | 0.5 | 20% → **31.1%** | 至多 4 × 100% 击杀触须（`40°`、`20 m`） | 是 | 触须吃多重不爆头；换弹/打空清零 |
| **[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)** | 2B | 12 | 0.5 | **2%** → **15.6%** | 天生无限穿人 | 是（穿墙） | 5 外圈 + 1 中心 = 6 束；`0.5 s` 换弹保满预热 |
| **[噬菌者](https://wfsim.app/weapons/Phage)** | 2B | 12 | 0.5 | **70%** → **74.2%** | 瞄准收束多射线 | 是 | 6 外圈 + 1 中心 = 7 束；天生病毒；最高下限 |
| **[导热聚焦枪](https://wfsim.app/weapons/Convectrix)** | 2A | 12 / 16 | 0.5 | **60%/80%** → **65.6%/82.1%** | 无（自带 `0.6 m` 穿透） | 是 | 2 束高切割，基础触发 `45%` |
| **[信条·量子切割器](https://wfsim.app/weapons/Tenet_Quanta)** | 2A | 10 | 0.5 | **50%** → **55.0%** | 无（`50 m` 最长常规射程） | 是 | 2 束；`1.0 s` 预热、`2.0 s` 保持 |
| **[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)** | 4B | 10 | 0.5 | 20% → **33.3%** | 2 跳 / `9 m` / 固定 **50%** | 是 | `5.0×` 暴伤；隐藏微波异常计入 GunCO |
| **[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)** | 4B | 12 | 0.5 | 20% → **31.1%** | 2 跳 / `8 m` / 固定 **60%** | 是（自带 `1 m`） | 蓄电池免弹药；支持穿透多起点连锁 |
| **[安培克斯](https://wfsim.app/weapons/Amprex)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 跳 / `10 m` / 50% 累乘 | 是 | 支持穿透多起点连锁 |
| **[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 跳 / `8 m` / 50% 累乘 | 是 | 穿透多起点；`2.0 s` 换弹清空预热 |
| **[翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 跳 / `6 m` / 80% 累乘（`50 m`） | 是 | 重枪（空战 `30 m` 链距）；支持穿透多起点 |
| **[伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)** | 3 | 8 | 0.5 | 20% → **36.7%** | `3.0 m` 球体 + 无限穿人 | **否** | 独立穿人开关；吃烈焰风暴；主要·压缩 0% |
| **[异化者](https://wfsim.app/weapons/Catabolyst) / 终幕** | 3 | 12 | 0.5 | 20% → **31.1%** | `0.7 m` 球体 + `9–19 m` 衰减 + 换弹榴弹 | **否** | `0.7 m` 半径锁死穿透为 `0` |
| **[盗贼](https://wfsim.app/weapons/Furis)（灵化）** | 1 | 12 | 1.0（槽） | **100%（无预热）** | `0.48 m` 宽扫（`10–16 m` 衰减） | 是 | 第 1 跳即满伤；加算 GunCO 不含进化 II |
| **[阿索代 Prime](https://wfsim.app/weapons/Athodai_Prime)（次要）** | 1 | 12 | 1.0 | 20% → **31.1%** | `4.0 m` 宽光束 + 无限穿人（`16 m`） | 是（自带 `2 m`） | 倾泻弹匣；爆头倍率锁死 `1×` |
| **[虫置](https://wfsim.app/weapons/vermisplicer_primary)（主 / 副）** | 4C / 2A | 12 | 0.5 | 主 20%→31.1% / 副 **100%** | 主：3 × 70% 分叉（`6 m`）；副：5 须 | 是（副 `1 m`） | 副手无预热；5 须均分基础触发 |
| **[冰凇 Prime](https://wfsim.app/weapons/Verglas_Prime)** | 1 | 12 | **1.0** | 20% → **31.1%** | 无 | 是 | `1.0` 发/跳；守护锁躯干（无爆头） |

---

## 七、常见误区与事实对照

> [!MYTH]
> **Myth**: 射线第 1 跳永远是固定 20%（[幻离子](https://wfsim.app/weapons/Phantasma)固定 15%），而且一停火预热就立刻清零。
> **Reality**: 首跳前时钟会先推进 `1 ÷ 射速` 秒，因此首跳随射速动态变化（**[幻离子](https://wfsim.app/weapons/Phantasma)**真实下限是 `2%`，仅在 `12` 射速下首跳为 `15.6%`）。停火后按目标保留 `0.8 秒` 无衰减，随后线性回落。

> [!MYTH]
> **Myth**: 多重射击对射线的提升和普通步枪一样只是线性。
> **Reality**: 直伤和触发次数线性缩放（`M`），但合并多重同时把单层 DoT 基底乘以 `M`，导致火/毒/电/毒气/切割持续异常按 **`M²` 平方级**增长（特例：**[幻离子](https://wfsim.app/weapons/Phantasma)**/**[噬菌者](https://wfsim.app/weapons/Phage)**中心束与球体边缘不吃多重）。

> [!MYTH]
> **Myth**: 猎人战备在射线上很弱，因为每跳只判定一次触发。
> **Reality**: 每跳虽只判一次 `30%`，但触发的切割直接吃合并后的 `M×` 基伤，长期期望 DPS 与普通步枪完全一致。

> [!MYTH]
> **Myth**: 射线长度卡或爆炸范围卡可以增加连锁跳跃距离。
> **Reality**: **凶恶延伸 / 毁灭扩展**只延长主射线（与**[视使之触](https://wfsim.app/weapons/Ocucor)**触须），**烈焰风暴**只扩大末端伤害球体，两者都不延长连锁链距。

> [!MYTH]
> **Myth**: 任何连锁射线插穿透都可以一穿多、多起点连锁。
> **Reality**: 凡 `半径 > 0` 的射线（**[托里德](https://wfsim.app/weapons/Torid)灵化**、**[异化者](https://wfsim.app/weapons/Catabolyst)**、**[伊格尼斯](https://wfsim.app/weapons/Ignis)**）穿透都会被锁死为 `0`，**[野猪](https://wfsim.app/weapons/Boar)灵化**也屏蔽穿透；仅 `半径 = 0` 的常规连锁射线（**[安培克斯](https://wfsim.app/weapons/Amprex)**、**[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**、**[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)**、**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**、**[翠雀](https://wfsim.app/weapons/Larkspur)**）支持穿透多起点。

> [!MYTH]
> **Myth**: [托里德](https://wfsim.app/weapons/Torid)普通形态和灵化形态的枪械异况规则是一样的。
> **Reality**: 两者完全相反：普通形态（榴弹+毒云）是**独立乘算**且含进化 II 白字基伤；灵化射线是**加算**且不含进化 II 白字基伤。

## 附录：全站持续型射线武器完整索引

| 武器 | 槽位 | 基础射速 | 每跳弹耗 | 基础下限 → 基础首跳 |
| --- | :---: | :---: | :---: | :---: |
| [伊格尼斯](https://wfsim.app/weapons/Ignis) | 主武器 | 8 | 1 | 20% → 36.7% |
| [伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith) | 主武器 | 8 | 0.5 | 20% → 36.7% |
| [信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [信条·量子切割器](https://wfsim.app/weapons/Tenet_Quanta) | 主武器 | 10 | 0.5 | 50% → 55.0% |
| [冷冻光束步枪](https://wfsim.app/weapons/Glaxion) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [冷冻光束步枪·破坏者](https://wfsim.app/weapons/Glaxion_Vandal) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [凝目](https://wfsim.app/weapons/gaze_primary) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [噬菌者](https://wfsim.app/weapons/Phage) | 主武器 | 12 | 0.5 | 70% → 74.2% |
| [安培克斯](https://wfsim.app/weapons/Amprex) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [导热聚焦枪](https://wfsim.app/weapons/Convectrix) | 主武器 | 12 | 0.5 | 60% → 65.6% |
| [导热聚焦枪（次要）](https://wfsim.app/weapons/Convectrix) | 主武器 | 16 | 0.5 | 80% → 82.1% |
| [巴什穆（次要射线）](https://wfsim.app/weapons/Basmu) | 主武器 | 12 | 1 | 20% → 33.3% |
| [幻离子](https://wfsim.app/weapons/Phantasma) | 主武器 | 12 | 0.5 | 2% → 15.6% |
| [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime) | 主武器 | 12 | 0.5 | 2% → 15.6% |
| [托里德 (灵化形态)](https://wfsim.app/weapons/Torid) | 主武器 | 8 | 1 | 20% → 36.7% |
| [猎豹 Prime（次要）](https://wfsim.app/weapons/Panthera_Prime) | 主武器 | 2 | 1 | 10% → 66.2% |
| [猎豹（次要）](https://wfsim.app/weapons/Panthera) | 主武器 | 2 | 1 | 10% → 66.2% |
| [突触生化枪](https://wfsim.app/weapons/Synapse) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [终幕·突触生化枪](https://wfsim.app/weapons/Coda_Synapse) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [绘墨](https://wfsim.app/weapons/Enkaus) | 主武器 | 12 | 0.5 | 40% → 48.3% |
| [虫置](https://wfsim.app/weapons/vermisplicer_primary) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [通量步枪](https://wfsim.app/weapons/Flux_Rifle) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [野猪 (灵化形态)](https://wfsim.app/weapons/Boar) | 主武器 | 7.5 | 1 | 20% → 37.8% |
| [野猪 Prime (灵化形态)](https://wfsim.app/weapons/Boar_Prime) | 主武器 | 8 | 1 | 20% → 36.7% |
| [量子切割器](https://wfsim.app/weapons/Quanta) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [量子切割器·破坏者](https://wfsim.app/weapons/Quanta_Vandal) | 主武器 | 12 | 0.5 | 20% → 31.1% |
| [MK1-盗贼 (灵化形态)](https://wfsim.app/weapons/MK1-Furis) | 副武器 | 12 | 1 | 100% |
| [信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [光谱切割器](https://wfsim.app/weapons/Spectra) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [光谱切割器·破坏者](https://wfsim.app/weapons/Spectra_Vandal) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [凝目](https://wfsim.app/weapons/gaze_secondary) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [努寇微波枪](https://wfsim.app/weapons/Nukor) | 副武器 | 10 | 1 | 20% → 33.3% |
| [原子矿融炮](https://wfsim.app/weapons/Atomos) | 副武器 | 8 | 1 | 20% → 36.7% |
| [咖玛腕甲枪](https://wfsim.app/weapons/Gammacor) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [安柏勒斯](https://wfsim.app/weapons/Embolist) | 副武器 | 8 | 0.5 | 30% → 44.6% |
| [异化者](https://wfsim.app/weapons/Catabolyst) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [循环离子枪](https://wfsim.app/weapons/Cycron) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [枢议·咖玛腕甲枪](https://wfsim.app/weapons/Synoid_Gammacor) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [盗贼 (灵化形态)](https://wfsim.app/weapons/Furis) | 副武器 | 12 | 1 | 100% |
| [终幕·异化者](https://wfsim.app/weapons/Coda_Catabolyst) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [虫置](https://wfsim.app/weapons/vermisplicer_secondary) | 副武器 | 12 | 0.5 | 100% |
| [视使之触](https://wfsim.app/weapons/Ocucor) | 副武器 | 12 | 0.5 | 20% → 31.1% |
| [赘骨 (灵化形态)](https://wfsim.app/weapons/Onos) | 副武器 | 2 | 1 | 100% |
| [赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor) | 副武器 | 10 | 0.5 | 20% → 33.3% |
| [阿索代 Prime（次要）](https://wfsim.app/weapons/Athodai_Prime) | 副武器 | 12 | 1 | 20% → 31.1% |
| [阿索代（次要）](https://wfsim.app/weapons/Athodai) | 副武器 | 12 | 1 | 20% → 31.1% |
| [冰凇](https://wfsim.app/weapons/Verglas) | 同伴武器 | 12 | 1 | 20% → 31.1% |
| [冰凇 Prime](https://wfsim.app/weapons/Verglas_Prime) | 同伴武器 | 12 | 1 | 20% → 31.1% |
| [泰瑟步枪](https://wfsim.app/weapons/Tazicor) | 同伴武器 | 12 | 0.5 | 20% → 31.1% |
| [阿塔克斯](https://wfsim.app/weapons/Artax) | 同伴武器 | 16.67 | 0.5 | 20% → 28.0% |
| [丽兹](https://wfsim.app/weapons/Lizzie) | 显赫武器 | 12 | 0.5 | 20% → 31.1% |
| [翠雀](https://wfsim.app/weapons/Larkspur) | 重型枪械 | 12 | 0.5 | 20% → 31.1% |
| [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime) | 重型枪械 | 12 | 0.5 | 20% → 31.1% |
| [送葬者](https://wfsim.app/weapons/Cortege) | 重型枪械 | 12 | 0.5 | 20% → 31.1% |
