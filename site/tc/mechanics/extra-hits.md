> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/tc/mechanics/extra-hits | Simulator: https://wfsim.app/tc/mechanics/extra-hits#extra-hit-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/extra-hits | Reuse: https://wfsim.app/tc/reuse

# 額外打擊段與隱藏物理面板

- **核心作用**: 在每次非致命命中旁額外生成一段**獨立的次級傷害實例**，擁有獨立跳字與異常判定
- **派系階梯**: 武器命中 **`F¹`** → 額外段 **`F²`** → 額外段 DoT **`F³`**（**爆炸觸發的真理腐咒**直擊即可達 **`F³`**）
- **DoT 基底規則**: 有傷害的額外段會取代 `Modded Base`（**全武器元素併入 DoT 基底**）；`0` 傷害段（**主要衰化**）則回退讀取觸發段基底
- **括號來源**: **劇毒鞭笞** → 武器**隱藏物理面板**（`271` 形態）· **真理腐咒** → 投射物直擊 · **元素彈藥** → 直接複製實得命中
- **元素彈藥槽位**: 全部 **6** 種來源共用**每把槍 1 個槽位**（`Max > Medium > Low`）；在**應感形態**下停用
- **擊殺歸屬陷阱**: 腳本額外段**不含弱點命中代理** — 尾刀擊殺會跳過 **摘首**、**激昂瞄具** 與 **迴避遁影**


> [!TLDR] 一覽重點 — 改變額外打擊段配裝思路的 5 條鐵則
> * **派系傷害三重乘算（`F³`）**：由於額外段會把已含 `F¹` 的觸發段再乘一次 `F`（`F²`），並用自身取代強制 DoT 的 `Modded Base`（`F³`），**戰吼 + 滅亡 Prime（`F = 2.55`）可把額外段 DoT 放大達 `16.58×`**——而且槍上所有元素 MOD（甚至冰凍或輻射）都會一起灌入這層 DoT 基底。
> * **劇毒鞭笞在投射物槍械上會讀取隱藏物理面板**：在 **271 個武器形態** 中，武器本體行為層的物理佔比與投射物卡面並不一致。以 **[阿利烏雙槍 Prime](https://wfsim.app/weapons/Akarius_Prime)**（卡面 `100% 衝擊`、隱藏 `10/80/10`）為例，插上 **`+120% 穿刺`** 對火箭直擊加成 `0%`，卻能讓劇毒鞭笞暴增 **`+34.3%`**。
> * **真理腐咒是唯一雙吃爆頭且能被爆炸觸發的額外段**：它改讀投射物直擊面板（避開劇毒鞭笞的隱藏物理錯位），能由每次 5 m **爆炸**引爆在 **`F³`** 下觸發並補回完整武器元素括號，且單次命中最多觸發 1 層虛空異常。
> * **全部 6 種元素彈藥爭搶同 1 個槽位，且在應感形態下停用**：**游絲步法**（`Max`）覆蓋 **即時補給 / 魔鬼符文 / 霜華 / 胃輕癱**（`Medium`），後者又覆蓋 **[偵察佐](https://wfsim.app/weapons/Reconifex)**（`Low`）。應感形態中一律不觸發額外元素彈藥——唯獨 **魔鬼符文的 `+30% × 強度` 射速** 在兩種情況下都持續生效。
> * **近戰連打與近戰濡染讀取截然相反的快照**：**近戰連打** 重播異況前快照（**`0%` 異況超量**、嚴格限定 1 階黃暴）；**近戰濡染** 則將異況後主命中廣播至 `20 m`（即使是 `0%` 佔比的強制架勢異常也能打出 **`F³` 滿基底 DoT**）。

## 核心公式

| 機制 | 公式 / 常數 | 適用範圍與例外 |
| --- | --- | --- |
| **技能額外段** | `ExtraHit = TriggerHit × Share × BracketCorr × SecondPart × F` | `TriggerHit` 已帶 `F¹`，故額外段為 **`F²`**；僅 **真理腐咒** 保留 `SecondPart`，其餘鎖死 `1×` |
| **派系階梯** | `武器命中 F¹ → 額外段 F² → 額外段 DoT F³` | `F = 1 + 派系 MOD + 戰吼`；**爆炸觸發的真理腐咒**直擊虛空傷害即達 **`F³`** |
| **額外段 DoT 跳傷** | `DoT 跳傷 = 0.5 × ExtraHit × (1 + 對應元素%) × S × F` | 有傷害額外段直接取代 `ModdedBase`；`0` 傷害段（**主要衰化**）回退讀取觸發段 `ModdedBase`（仍為 `F³`） |
| **括號來源** | `Card = 1 + ΣE + Σ(w_card × m_k)` vs `Hidden = 1 + ΣE + Σ(w_hidden × m_k)` | **元素彈藥** 直接複製命中（`1`）；**真理腐咒** 讀投射物直擊；**劇毒鞭笞** 讀隱藏行為層（`271` 形態） |
| **近戰連打** | 1 階黃暴重播異況前快照：**`0% 異況超量`**、`F¹` 直擊 / `F²` DoT | 重新擲骰暴擊與觸發；無法觸發劇毒鞭笞、真理腐咒或近戰濡染 |
| **近戰濡染** | 向 `20 m` 廣播異況後主命中：`F₁·F₂` 直擊 / `F₁·F₂²` DoT（同派系 **`F³`**） | 擴散全部 10 種元素異常；`0%` 佔比強制異常直傷為 `0` 卻仍享滿基底 DoT |

---

## 1. 所有額外打擊段的共同鐵律

普通元素增益（如 **電擊震盪**）是併入武器本身的 MOD 池計算。**額外打擊段**則會在每次非致命命中旁生成一段**獨立的次級傷害實例**，擁有自己的跳字與異常觸發判定。

```text
Weapon Hit (F^1, Crit, Part)
  |-- Killing blow --> Stops (no Extra Hit)
  |-- Target survives --> Extra Hit (F^2, inherits Crit, no re-roll)
        * Toxic Lash     -> rebuilds bracket from weapon HIDDEN IPS (271 mismatched modes)
        * Xata's Whisper -> reads PROJECTILE direct panel + 2x weakpoint + triggers off Blast
        * Elemental Ammo -> copies landed quantized hit directly (1 shared slot: Max > Med > Low)
        --> Forced Status DoT uses Extra Hit as Modded Base (all elements enter base + F^3)
```

所有技能額外段都遵守 **5 條共同規則**：
1. **逐次命中觸發**：每一顆多重彈丸、直擊、爆炸範圍、光束跳動、連鎖跳躍、穿透命中、彈跳、近戰揮砍與震地衝擊波，都會各自觸發獨立的額外段。
2. **擊殺門控**：若觸發段本身已經擊殺目標，額外段不會結算。
3. **繼承暴擊而不重擲**：技能額外段直接乘在已完成結算的觸發段上（繼承暴擊、弱點與 `F¹`），不會重擲暴擊，也不會把 **Devouring Attrition** 平方（`21×` 絕不會變成 `441×`）。
4. **彼此絕不串聯**：**劇毒鞭笞**、**真理腐咒** 與 **元素彈藥** 絕不會互相觸發；同時開啟時，它們嚴格以主武器命中為起點平行運作。
5. **走完整目標減傷**：每段額外段皆獨立經過護盾、超量防護（虛空 `×1.5`）、護甲與生命抗性結算（毒素繞過護盾）。

### 派系傷害三重乘算階梯

| 傷害步驟 | 次方 | 滅亡 Prime（`+55%`，`F = 1.55`） | 戰吼（`+100%`）+ 滅亡 Prime（`F = 2.55`） |
| --- | :---: | :---: | :---: |
| 武器直擊 | `F¹` | `1.55×` | `2.55×` |
| 普通武器 DoT / 爆炸引爆 | `F²` | `2.40×` | `6.50×` |
| **額外段直擊**（與 **近戰濡染** 擴散直擊） | **`F²`** | **`2.40×`** | **`6.50×`** |
| **額外段 DoT**（與 **爆炸觸發真理腐咒** / **濡染 DoT**） | **`F³`** | **`3.72×`** | **`16.58×`** |

### 異常基底取代 vs. 零傷害回退

```text
額外段傷害   = 觸發命中 × 佔比 × 括號修正 × F                  （已包含全部元素 + F²）
額外段 DoT 跳傷 = 0.5 × 額外段傷害 × (1 + 對應元素%) × S × F    （達到 F³）
```

* **全部元素 MOD 都併入 DoT 基底**：冰凍或輻射 MOD 平常從不放大普通毒素異常，但在劇毒鞭笞、游絲步法或毒素即時補給下，它們會放大觸發段 → 放大額外段 → 放大毒素 DoT 基底。
* **同元素雙重乘算**：`+90% 毒素` 會先透過元素括號放大額外段，接著再以 `(1 + 0.90)` 乘上強制毒素 DoT。
* **零傷害例外（**主要衰化**）**：`0%` 傷害拆段不會取代基底，因此其強制異常會回退讀取**觸發段的 `Modded Base`**（排除元素 MOD），但仍享有 **`F³`**。

### 擊殺歸屬與弱點擊殺的分流

尾刀擊殺歸屬於觸發武器本身，**但弱點擊殺條件會一分為二**：

| 擊殺觸發條件類型 | 代表效果 | 真理腐咒 / 元素彈藥爆頭擊殺？ | 劇毒鞭笞擊殺？ |
| --- | --- | :---: | :---: |
| **標準武器擊殺** | **主要無情**、**激昂膛室** | **是** | **是** |
| **弱點命中代理擊殺** | **主要摘首 / 次要摘首**、**激昂瞄具 / 激昂準心**、**Cyte-09 迴避遁影** | **否**（不含弱點命中代理） | **否**（強制軀幹） |
| **純頭部部位擊殺** | **Pax Bolt**、**[肆飆](https://wfsim.app/weapons/Perigale)**、**堅韌鏈結**、札日曼應感進化 | **是**（複製頭部部位） | **否**（強制軀幹） |

> [!BUILD]
> 如果你的配裝仰賴 **主要摘首 / 次要摘首**、**激昂瞄具** 或 **Cyte-09 迴避遁影** 續時，務必留意 **真理腐咒** 或 **即時補給**——只要額外段收掉最後一絲血量，該次弱點擊殺便不會計入代理檢查。

### 全體 11 位額外段成員總覽

| 類別 | 成員 | 基礎佔比（`100%` 強度） | 元素 | 異常 | 弱點 | 括號 / 快照 | 吃爆炸？ | 核心限制 |
| --- | --- | :---: | :---: | :---: | :---: | --- | :---: | --- |
| **行為層重算** | **劇毒鞭笞**（Saryn 3） | 槍械/[戰刃](https://wfsim.app/weapons/Glaive)投擲 `30%` · 近戰 `60%` | 毒素 | **強制** | `1×` | 武器**隱藏物理面板** | 否 | 近戰 `2×`，投擲[戰刃](https://wfsim.app/weapons/Glaive) `1×`；延遲副射會切回主射 |
| **武器化傷害包** | **真理腐咒**（Xaku 1） | `26%` | 虛空 | `1` 次擲骰（上限 1） | **`2×`** | 投射物**直擊** | **是（`F³`）** | 對 5 m 爆炸鄰近目標生效；屏蔽 `441×` 損耗 |
| **元素彈藥** | **游絲步法**（Oraxia 4） | `40%` / 攀牆 `80%` | 毒素 | **強制** | `1×` | 實得命中複製 | 否 | **Max** 優先；主/副武含蓄電池；排除應感形態 |
| **元素彈藥** | **即時補給**（Cyte-09 2） | `25%` / 狙擊 `50%` | 自選（10 種） | **強制** | `1×` | 實得命中複製 | 否 | **Med** 優先；換彈清空；排除蓄電池/[魔典](https://wfsim.app/weapons/Grimoire)/應感 |
| **元素彈藥** | **魔鬼符文**（Uriel） | `30%`（+`30%` 射速） | 火焰 | **強制** | `1×` | 實得命中複製 | 否 | **Med** 優先；`10 秒 × 持續`；**射速在應感與 Oraxia 下續存** |
| **元素彈藥** | **霜華**（Narin） | 固定 `50%` | 冰凍 | **強制** | `1×` | 實得命中複製 | 否 | **Med** 優先；固定 `15 秒`；支援蓄電池；排除應感 |
| **元素彈藥** | **胃輕癱**（Grendel） | `15%–75%`（`5×15%`） | 毒氣 | **強制** | `1×` | 實得命中複製 | 否 | **Med** 優先；隨吞食數縮放（上限 5）；排除應感 |
| **元素彈藥** | **[偵察佐](https://wfsim.app/weapons/Reconifex)** 換彈 | 固定 `25%` | 火焰 | **強制** | `1×` | 實得命中複製 | 否 | **Low** 優先（永不覆蓋其他增益）；換彈清空 |
| **零傷害拆段** | **主要衰化** | `0%` | 拆解元素 | **強制** | `1×` | 觸發段 `Modded Base`（`F³`） | 否 | 主要賦能；複合異常滿 10 層觸發 |
| **近戰 #1** | **近戰連打** | `100%`（1 階黃暴） | 同段 | 重新擲骰 | 繼承 | 異況前（`0%` 異況、`F¹`/`F²`） | 否 | 重擊/[戰刃](https://wfsim.app/weapons/Glaive)/劍氣皆可；不觸發鞭笞/腐咒/濡染 |
| **近戰 #2** | **近戰濡染** | 元素佔比 | 擴散異常 | **強制** | `1×`（含 `V₁` 爆頭） | 異況後（`F₁·F₂` / `F₁·F₂²`） | 否 | `20 m` 擴散；`0%` 佔比強制異常仍享滿基底 DoT |

---

## 2. 劇毒鞭笞與隱藏物理面板


### 核心規則：近戰 2× vs. 投擲戰刃 1×

**劇毒鞭笞**（Saryn 3，`20 / 24 / 26 / 30% × 強度`，100% 強制毒素，引爆 **毒性孢子**，生成 **感染毒霧**）：
1. **近戰 `2×` vs. 投擲[戰刃](https://wfsim.app/weapons/Glaive) `1×`**：近身揮砍、順劈與震地皆享 **`2×`（`60% × 強度`）**；飛在空中的**投擲[戰刃](https://wfsim.app/weapons/Glaive)飛行與重擊引爆**按遠程命中結算（**`1×` / `30% × 強度`**）。
2. **強制 `1×` 軀幹且不吃異常傷害**：拒絕所有異常來源的傷害（**爆炸引爆、電弧、毒氣雲絕不觸發劇毒鞭笞**）。
3. **永遠讀取武器當前啟用的碰撞行為層**：絕不查詢投射物實體 → 直接造就 271 個形態的隱藏物理錯位。
4. **聚合後增益雙吃**：無條件的聚合後傷害增益（例如 Lavos 的 **轉價形成**）會同時放大主命中與劇毒鞭笞重建後的括號。
5. **單通道 `+1,596.875%` 封頂**：與真理腐咒共用——若任一配裝後傷害通道超過 `15.96875×`（`511/32`），歸一化會將所有通道等比例下縮。

#### 演算驗證：為何 30% 劇毒鞭笞能超越普通武器毒素異常（100% 強度即高出 +30.2%）

即中武器：`100` 基礎、`+165%` 基傷（`2.65×`）、`+90%` 冰凍 + `+90%` 毒素（`2.80×`）、`+55%` 派系（`F = 1.55`）、`100%` 強度（`30%` 鞭笞）、無護甲軀幹命中：

| 組成 | 算式 | 直傷 / 跳傷 | 6 跳總計 | 派系次方 |
| --- | --- | :---: | :---: | :---: |
| 配裝後基礎 | `100 × 2.65` | `265.0` | — | — |
| 武器直擊 | `265 × 2.80 × 1.55` | **`1,150.1`** | — | `F¹` |
| 普通武器毒素 DoT | `0.5 × 265 × 1.90 × 1.55²` | `604.8` | `3,629.0` | `F²` |
| 劇毒鞭笞額外段 | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | `F²` |
| **劇毒鞭笞強制毒素 DoT** | `0.5 × 534.8 × 1.90 × 1.55` | **`787.5`** | **`4,724.9`** | **`F³`** |

在 `200%` 技能強度（`60%`）下，每跳更達 `1,575.0`——是普通毒素異常的 **`2.6×`**。


### 為何投射物卡面與劇毒鞭笞會不一致

* **即中槍械與光束武器**直接由武器層級的碰撞行為面板結算傷害（卡面與行為層 100% 一致）。
* **投射物武器**（弓箭、發射器、釘槍、電漿槍、投擲副手、投擲[戰刃](https://wfsim.app/weapons/Glaive)）則把卡面、直擊與爆炸傷害存放在獨立的**投射物實體**上。閒置的武器層級碰撞行為則保留了**預設三等分模板（`33.3/33.3/33.3`）**或**繼承自母模板的比例**。

```text
卡面括號     = 1 + ΣElem% + (w_card_I × m_I + w_card_P × m_P + w_card_S × m_S)
劇毒鞭笞括號 = 1 + ΣElem% + (w_hidden_I × m_I + w_hidden_P × m_P + w_hidden_S × m_S)
```

元素 MOD（`ΣElem%`）運作完全正常；**物理 MOD 與裂罅 IPS 詞條（`m_k`）則嚴格按 `w_hidden` 權重縮放**。

#### 演算驗證：阿利烏雙槍 Prime（+120% 穿刺對火箭加成 0%，對劇毒鞭笞卻 +34.3%）

**[阿利烏雙槍 Prime](https://wfsim.app/weapons/Akarius_Prime)** 卡面為 **`100% 衝擊`**，但隱藏碰撞行為層為 **`10% 衝 / 80% 穿 / 10% 切`**。以 `100` 基礎、`+180%` 元素（`2.80` 括號）、`F = 1.0` 為例：

| 新增 MOD | 卡面括號 | 火箭命中 | 隱藏括號 | 劇毒鞭笞（30%） | 相較基準 | 即時補給（25%） | 相較基準 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| 基準（`+180%` 元素） | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% 衝擊**（**強力猛擊**） | `4.00` | `400.0`（`+42.9%`） | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% 穿刺**（**槍膛**） | `2.80` | `280.0`（`+0.0%`） | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% 切割**（**致殘槍彈**） | `2.80` | `280.0`（`+0.0%`） | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |


### 六種隱藏面板模式（共 271 個錯位形態）

| 隱藏模式 | 形態數 | 隱藏佔比（衝/穿/切） | 代表武器 |
| --- | :---: | :---: | --- |
| **預設三等分** | `182` | `33.3 / 33.3 / 33.3` | **[迅發電漿炮 Prime](https://wfsim.app/weapons/Acceltra_Prime)**、**[赤毒 布拉瑪](https://wfsim.app/weapons/Kuva_Bramma)**、**[赤毒 沙皇](https://wfsim.app/weapons/Kuva_Zarr)**、**[螺釘步槍 Prime](https://wfsim.app/weapons/Boltor_Prime)**、**[樂銃](https://wfsim.app/weapons/Laetum)**（應感形態）、**[梵魔](https://wfsim.app/weapons/Phenmor)**（基礎）、**[赤毒 阿陽加](https://wfsim.app/weapons/Kuva_Ayanga)**、**[翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)**（蓄力）、**[捕月](https://wfsim.app/weapons/catchmoon_primary)**，以及全部 13 把投擲近戰 / [戰刃](https://wfsim.app/weapons/Glaive) |
| **自訂繼承** | `49` | 武器專屬 | **[阿利烏雙槍 Prime](https://wfsim.app/weapons/Akarius_Prime)**（`10/80/10`）、**[樂銃](https://wfsim.app/weapons/Laetum)** 基礎（`10/80/10`）、**[斐獵](https://wfsim.app/weapons/Felarx)** 基礎（`28/42/30`）、**[交電步槍 Prime](https://wfsim.app/weapons/Alternox_Prime)**（`75/15/10`）、**[赤毒 查庫爾](https://wfsim.app/weapons/Kuva_Chakkhurr)**（`37/29/34`）、**[墓指](https://wfsim.app/weapons/tombfinger_primary)**（`0/50/50`）、**[宰魔](https://wfsim.app/weapons/Zymos)**（`43/10/47`）、**[極速電磁步槍](https://wfsim.app/weapons/Velocitus)**（`40/35/25`） |
| **純衝擊** | `27` | `100 / 0 / 0` | **[赤毒 食人女魔](https://wfsim.app/weapons/Kuva_Ogris)**、**[墓悼者 Prime](https://wfsim.app/weapons/Epitaph_Prime)**、**[蘭卡](https://wfsim.app/weapons/Lanka)**、**[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)**（應感範圍）、**[梵魔](https://wfsim.app/weapons/Phenmor)**（應感形態）、**[棱晶 安格斯壯](https://wfsim.app/weapons/Prisma_Angstrum)**（應感形態）、**[米特爾](https://wfsim.app/weapons/Miter)**（基礎）、**[勾瘩 孢索肢囊](https://wfsim.app/weapons/Coda_Bassocyst)**、**[噬蛇弩 Prime](https://wfsim.app/weapons/Nagantaka_Prime)**（次要） |
| **純元素（`0%` 物理）** | `10` | `0 / 0 / 0` | **[碎裂者 Prime](https://wfsim.app/weapons/Astilla_Prime)**、**[斐獵](https://wfsim.app/weapons/Felarx)**（應感形態）、**[席多 Prime](https://wfsim.app/weapons/Cedo_Prime)**（次要）、**[武使之力](https://wfsim.app/weapons/Battacor)**、**[科林斯](https://wfsim.app/weapons/Corinth)**（次要）、**[阿凡提](https://wfsim.app/weapons/Afentis)**（基礎）— 物理 MOD 加成為 `0%` |
| **純切割** | `2` | `0 / 0 / 100` | **[猛毒](https://wfsim.app/weapons/Komorex)**、**[曼多重砲](https://wfsim.app/weapons/Mandonel)**（基礎）— 切割 MOD 以 `100%` 權重生效 |
| **純穿刺** | `1` | `0 / 100 / 0` | **[哈帕克](https://wfsim.app/weapons/Harpak)**（次要魚叉） |

### 切換模式與延遲副射重置

* **應感與副射切換翻轉**：**[斐獵](https://wfsim.app/weapons/Felarx)**（`28/42/30` → 應感 `0/0/0`）· **[樂銃](https://wfsim.app/weapons/Laetum)**（`10/80/10` → `33/33/33`）· **[梵魔](https://wfsim.app/weapons/Phenmor)** 與 **[棱晶 安格斯壯](https://wfsim.app/weapons/Prisma_Angstrum)**（`33/33/33` → `100% 衝`）· **[米特爾](https://wfsim.app/weapons/Miter)**（`100% 衝` → `33/33/33`）· **[豪豬 Prime](https://wfsim.app/weapons/Hystrix_Prime)**（毒針 `60/10/30`，冰/火/電針 `33/33/33`）· **[交電步槍 Prime](https://wfsim.app/weapons/Alternox_Prime)**（`75/15/10` → 次要 `33/33/33`）· **[馭風](https://wfsim.app/weapons/Aeolak)**（`33/33/33` → 次要 `37/29/34`）。
* **投擲近戰（**[戰刃 Prime](https://wfsim.app/weapons/Glaive_Prime)**、**[索瑞絲](https://wfsim.app/weapons/Xoris)**、**[惡狼戰鎚](https://wfsim.app/weapons/Wolf_Sledge)**）**：揮砍讀取卡面物理 + `2×` 鞭笞；投擲與引爆翻轉為 `33/33/33` + `1×` 鞭笞。
* **延遲次要射擊（**[教條 漫射者](https://wfsim.app/weapons/Tenet_Plinx)**、**[疫囊毒砲](https://wfsim.app/weapons/Bubonico) / [勾瘩 疫囊毒砲](https://wfsim.app/weapons/Coda_Bubonico)**）**：在榴彈或漩渦引爆之前，啟用中的行為層已切回主要射擊，因此劇毒鞭笞會改讀主要射擊的面板。
* **地面重型槍械**：重型武器表會覆寫基礎行為（例如 **[赤毒 阿陽加](https://wfsim.app/weapons/Kuva_Ayanga)** 會從 `80% 切割` 切換為 `33/33/33`）。

---

## 3. 真理腐咒：武器化傷害包與爆炸 F³

### 弱點雙吃、1 層虛空上限與 Devouring Attrition 保護

**真理腐咒**（Xaku 1，`20 / 22 / 24 / 26% × 強度` 虛空傷害，在 Archwing 空戰中減半）會現場建構一份完整的武器歸屬傷害包：
1. **唯一雙吃弱點與爆頭的額外段**：面對一發 `1,000` 基礎傷害打中 `3×` 爆頭且 `F = 1.55`（實傷 `4,650`）的命中，劇毒鞭笞（`30%`、`1×` 軀幹）打出 `2,162.3`，而真理腐咒（`26%`、吃第二次 `3×` 爆頭）卻能打出 **`5,621.9`（高出 `2.60×`）**。
2. **單次異常擲骰，上限 1 層虛空**：即便武器觸發機率高達 `400%`，真理腐咒單次命中最多也只會施加 1 層虛空異常。
3. **Devouring Attrition 防護**：真理腐咒結算瞬間會暫時屏蔽非暴擊 `21×`，絕不會平方成 `441×`。固定暴擊率來源（**復仇者賦能**、穿刺異常）可讓真理腐咒觸發暴擊，但基礎暴擊傷害從 `1.0×` 起算（需搭配固定暴傷如 **堅韌鏈結** `+1.2×` 或 **冰凍** 異常才會增傷）。
4. **Helminth 技能槽位順序**：真理腐咒與劇毒鞭笞結算時會彼此靜音，並按技能槽順序先後結算（槽位 `1/2` 的真理腐咒先於槽位 `3` 的劇毒鞭笞；槽位 `4` 的真理腐咒在後）。

### 投射物直擊面板分支

* **即中、光束、近戰**：讀取武器當前碰撞行為層（與劇毒鞭笞一致）。
* **投射物武器**：**只讀取投射物的直擊面板**——在直擊時避開劇毒鞭笞的隱藏物理錯位，**但在範圍爆炸上依然讀取直擊面板**。舉例：**[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感範圍爆炸為 `70 穿刺 + 70 火焰`，而其直擊面板是 `100% 衝擊`——因此在範圍爆炸上，`+120% 衝擊` 能把真理腐咒推升到 `2.2×`，`+120% 穿刺` 卻加成 `0%`。任何固定額外武器傷害則均分給各正值基礎通道。

### 爆炸引爆聯動（5 m 鄰近目標直達 F³）

**爆炸**引爆本身已經攜帶 **`F²`** 且不含元素 MOD（`括號 = 1`）。由於劇毒鞭笞與元素彈藥都會攔截異常來源的傷害，**真理腐咒是唯一能被爆炸引爆觸發的額外段**——額外疊上 **`F³`** 並**補回武器完整的元素與物理括號**：
* **`1.5 秒` 單層到期**：每層在存活宿主身上到期引爆（`0.30 × Modded Base × F²`）皆觸發 1 次真理腐咒。
* **10 層引爆或擊殺時的 `5 m` 爆炸範圍**：`5 m` 內每名存活鄰近敵人承受匯總爆炸傷害（`3.0 × Σ基底 × F²`），並各自觸發 **1 次 `F³` + 完整武器括號的真理腐咒**。

#### 演算驗證：26% 真理腐咒由 10 層爆炸觸發時，單擊反超爆炸本身（+13%）

`265` 配裝後基礎（`100` + `+165%`）、`+180%` 元素（`2.80×`）、`+55%` 派系（`F = 1.55`）、`100%` 強度（`26%` 真理腐咒）：
```text
5 m 鄰近敵人承受 10 層爆炸範圍（F²，無元素）         = 3.0 × 265 × 1.55²            = 1,910.0
該鄰近敵人觸發的真理腐咒（F³ + 2.80× 武器括號）      = 1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2
```
這單發 `26%` 虛空傷害（`2,155.2`）直接超越 10 層爆炸本身（`1,910.0`）**13%**，是直擊軀幹所觸發真理腐咒（`463.5`）的 **`4.65×`**，同時還會生成虛空磁泡把後續子彈拉回怪群中。


---

## 4. 元素彈藥家族（全部 6 種來源）

**游絲步法**（Oraxia 4）、**即時補給**（Cyte-09 2）、**魔鬼符文**（Uriel 被動）、**霜華**（Narin 被動）、**胃輕癱**（Grendel 強化）與 **[偵察佐](https://wfsim.app/weapons/Reconifex)** 主動裝填，全數經由**同一套共用元素彈藥處理管線**結算，並在每把槍械上競爭**同一個槽位**（同時納入競爭的還有度維里王令與玉萬峰的 `50%` 冰凍 Iceblade of Narin 祝福）。

### 共用直接複製管線與 1/32 量化

1. **直接複製實得命中（零隱藏物理錯位）**：加總該命中經 `1/32` 量化（`0.03125` 步階）後的物理 / 元素 / 虛空 / Tau 通道佔比（排除處決與過場傷害）。在三等分武器（`33.3% × 3`）上，三通道各量化為 `11/32`，合計 `33/32 = 1.03125`——白賺 **`+3.125%`** 增幅。
2. **100% 強制異常與 `F² / F³` 階梯**：將所有武器元素 MOD 併入 DoT 基底（在 **胃輕癱** 毒氣上，全部武器元素會進入 `75%` 額外段基底，而外層毒氣跳傷僅吃字面毒氣加成，如 **毒氣彈頭**）。
3. **鎖定 `1×` 弱點且徹底封鎖暴擊**：連戰甲級固定暴擊率增益也無法讓元素彈藥暴擊。
4. **僅限基礎形態的主 / 副武器槍械**：在**應感形態**下停用（基礎形態仍可用）；不支援近戰、Archwing 槍械、爆炸引爆與其他腳本額外段（劇毒鞭笞與真理腐咒可與勝出的那 1 個元素彈藥平行共存）。
5. **無弱點命中代理**：尾刀擊殺不會疊加摘首、激昂瞄具 / 激昂準心或 Cyte-09 迴避遁影。

### 6 位成員完整矩陣與優先級疊層（`Max > Medium > Low`）

每把槍械同時僅會有 **1 個** 元素彈藥增益生效，依階層決出（`Max > Medium > Low`，同屬 `Medium` 時取實算佔比最高者；高優先級結束後，低優先級增益會自動恢復接手）：

| 特性 | **游絲步法**（Oraxia 4） | **即時補給**（Cyte-09 2） | **魔鬼符文**（Uriel） | **霜華**（Narin） | **胃輕癱**（Grendel） | **[偵察佐](https://wfsim.app/weapons/Reconifex)** 換彈 |
| --- | --- | --- | --- | --- | --- | --- |
| **元素** | **毒素** | 自選（**10** 種） | **火焰**（+ 射速） | **冰凍** | **毒氣** | **火焰** |
| **基礎佔比** | `40%`（攀牆 `80%`） | `25%`（狙擊 / **[抹殺者](https://wfsim.app/weapons/Neutralizer)** `50%`） | `30%`（+`30%` 射速） | 固定 `50%` | 每敵 `15%`（5 敵 `75%`） | 固定 `25%` |
| **吃技能強度** | **是** | **是**（施放快照） | **是**（注入時鎖 `100%`） | **否**（固定 `15 秒`） | **否**（等級 × 吞食數） | **否** |
| **隊友共享** | 自身 | **小隊**（2 包） | **小隊**（`10 秒 × 持續`） | 自身 / 客端符文 | 自身 | 自身 |
| **蓄電池與[魔典](https://wfsim.app/weapons/Grimoire)** | **支援** | **排除**（**[元滅](https://wfsim.app/weapons/Nataruk)**、**[雷霆](https://wfsim.app/weapons/Fulmin)**、**[舍杜](https://wfsim.app/weapons/Shedu)**、**[疫囊毒砲](https://wfsim.app/weapons/Bubonico)**、**[循環離子槍](https://wfsim.app/weapons/Cycron)**、**[漫射者](https://wfsim.app/weapons/Plinx)**、**[雙角蛇](https://wfsim.app/weapons/Basmu)**、**[通量步槍](https://wfsim.app/weapons/Flux_Rifle)**、**Pax Charge**、**[魔典](https://wfsim.app/weapons/Grimoire)**） | **支援** | **支援** | **支援** | 不適用 |
| **應感形態** | **排除** | **排除** | **排除**（**射速照常生效**） | **排除** | **排除** | 不適用 |
| **裝填時清空** | 否 | **是** | 否 | 否 | 否（腹內 > 0 期間） | **是** |
| **槽位優先級** | **Max（`第 1`）** | Medium（`第 2`） | Medium（`第 2`） | Medium（`第 2`） | Medium（`第 2`） | **Low（`第 3`）** |

* **Uriel 的[分離](https://wfsim.app/weapons/Deconstructor)式增益**：**魔鬼符文**的 `+30% × 強度` 射速是獨立的標準射速增益（與射速 MOD 加算）——即便切換進**應感形態**，或元素彈藥槽位被 **游絲步法** 搶佔，這條射速增益依然持續生效。
* **即時補給與非蓄電池弓箭**：從備彈消耗彈藥的常規弓箭（**[恐懼](https://wfsim.app/weapons/Dread)**、**[如意](https://wfsim.app/weapons/Cinta)**、**[帕里斯 Prime](https://wfsim.app/weapons/Paris_Prime)**）與 **[墓悼者 Prime](https://wfsim.app/weapons/Epitaph_Prime)** 皆**可正常獲得**即時補給；掛有蓄電池旗標的 **[元滅](https://wfsim.app/weapons/Nataruk)** 與裝備 **Pax Charge** 的組合槍則不行。

### 酸性彈藥與屍爆連鎖（`F¹ → F² → F³`）

在 **[鱷神](https://wfsim.app/weapons/Sobek) / [赤毒 鱷神](https://wfsim.app/weapons/Kuva_Sobek)** 上，**酸性彈藥**會使被擊殺目標在 `10 m` 半徑內引爆，造成 `450 腐蝕 + 目標基礎最大生命值 45% 的爆炸傷害`（線性距離衰減、`0%` 暴擊、`0%` 觸發）。由於此爆炸歸屬於武器本身：
1. **爆炸吃 `F¹`、額外段吃 `F²`、額外段 DoT 吃 `F³`**：範圍內存活的鄰近敵人會直接以這段 `45% 最大生命` 爆炸為觸發源，觸發 **真理腐咒**、**劇毒鞭笞** 與生效中的 **元素彈藥**。
2. **額外段直擊擊殺可連鎖；異常擊殺不可（更新 44.1.3）**：爆炸直傷或額外段直擊造成的擊殺會立即引爆鄰近目標自身的酸性彈藥；但若敵人是死於酸性彈藥額外段所掛上的後續 DoT 異常，則不會再次觸發酸性彈藥。

---

## 5. 零傷害異常拆段：主要衰化 vs. 次要阻礙

面對身上已疊滿 **10 層** 複合異常的目標時，**主要衰化**會生成一段 **`0%` 傷害的額外段**，隨機強制施加其 2 種組成基礎元素之一（`50/50`，且不消耗原本的複合異常層數）：

| 滿 10 層複合異常 | `50/50` 拆解基礎元素 |
| --- | :---: |
| **爆炸** / **輻射** / **毒氣** | 火焰或冰凍 · 火焰或電擊 · 火焰或毒素 |
| **磁力** / **病毒** / **腐蝕** | 冰凍或電擊 · 冰凍或毒素 · 電擊或毒素 |

* **零傷害回退基底 + `F³`**：回退讀取觸發命中的 `Modded Base`（不含元素 MOD），同時仍吃滿 **`F³`**。
* **丟棄命中部位**：重新建立傷害包且不複製頭部 / 弱點部位（相比之下，**次要阻礙**是就地修改原傷害包，因而保留原命中部位）。
* **單次回呼去重**：同一次命中若有多種滿 10 層複合異常同時擲出同一基礎元素，該基礎元素最多只會施加 1 層（擲出不同元素則會一併施加）。

---

## 6. 近戰額外段賦能：雙快照分流

**近戰連打** 與 **近戰濡染** 之所以表現宛如鏡像兩端，是因為它們各自擷取了揮砍管線上的**兩份不同快照**：

```text
Melee Swing (Stance / Heavy / Follow-Through)
  |-- Snapshot #1 (Pre-Step1: 0% CO, no Faction, unrolled Crit)
  |     --> Melee Duplicate (Tier-1 yellow crit only): 0% CO, F^1 hit / F^2 DoT, fresh crit/status
  v
Step 1: Apply CO + Faction F1 + Weakpoint + Crit Roll
  |-- Snapshot #2 (Post-Step1: carries V1 CO, F1, V1 Weakpoint, Crit)
        --> Melee Influence (20m on Elec proc): F1*F2 direct / F1*F2^2 DoT (F^3 same faction)
            (0%-share forced elemental procs deal 0 direct, yet full-base DoT)
```

### 近戰連打：1 階黃暴重播與 0% 異況超量
滿級（`100%` 機率）在**嚴格 1 階黃色暴擊**時重播該次揮砍：
1. **吃完全部暴擊增益後的嚴格 1 階門控**：拒絕非暴擊以及橙暴 / 紅暴（`暴擊階級 ≥ 2`）。**急進猛突**、**盛怒進逼**、**復仇者賦能**、**穿刺**（`+5%–+25%`）與 **私法** 升階全都在門控*之前*結算（因此私法把黃暴升成橙暴會導致連打失效）。
2. **廣泛適用範圍**：涵蓋輕擊、重擊、**投擲[戰刃](https://wfsim.app/weapons/Glaive)彈跳與重擊引爆**、槍刃射擊、**[夸瑟](https://wfsim.app/weapons/Quassus)** 飛刃，以及近戰劍氣（**[顯赫刀劍](https://wfsim.app/weapons/Exalted_Blade)**、**[沙漠之風](https://wfsim.app/weapons/Desert_Wind)**、**[噬暗](https://wfsim.app/weapons/Syam)**、**[輝伐](https://wfsim.app/weapons/Corufell)**、**[憎恨](https://wfsim.app/weapons/Hate)** 應感）。震地衝擊波（基礎 `0%` 暴擊）則須仰賴固定暴率增益。
3. **第 2 擊 `0%` 異況超量**：將 Step1 之前的快照以 DoT 類型重播——跳過異況超量，但完整保留壓迫點、架勢 / 重擊倍率、跟進倍率與弱點倍率。
4. **派系僅吃一次（`F¹`/`F²`）且零跨段觸發**：重新擲骰暴擊與觸發、`+0` 連擊數、可再次觸發 **碎裂衝擊**，且**絕不會觸發劇毒鞭笞、真理腐咒、近戰濡染或連打自身**。

### 近戰濡染：異況後快照、0% 佔比強制異常與 F³ 擴散
近戰觸發電擊異常時有 `20%` 機率開啟 **`18 秒`、`20 m`** 擴散視窗（無視視線；生效期間無法刷新）：
1. **擴散全部 10 種元素異常**（包含架勢與重擊的強制元素異常）。排除物理 IPS、虛空、浮空，以及所有腳本額外段異常（劇毒鞭笞、真理腐咒、元素彈藥絕不會啟動或經由濡染擴散）。
2. **一次性烘焙主受害者 `V₁` 的全部乘區（`B₁`）**：`V₁` 身上的異況超量、近戰爆頭（`3×`）、暴擊與 `F₁` 全部鎖進 `B₁`。周圍鄰近敵人 `V₂` 承受 `1×` 軀幹命中，不會重算異況超量也不會重擲暴擊。
3. **`0%` 佔比強制異常依然擴散滿基底 DoT**：
   ```text
   擴散直傷 = (B₁ × F₂) × 元素佔比                 （同派系 F₁·F₂ = F²；佔比 0% 時直傷為 0）
   擴散 DoT = 快照完整 (B₁ × F₂)，跳傷再乘 F₂        （無視佔比；同派系 F₁·F₂² = F³）
   ```

> [!BUILD]
> 使用 **近戰連打** 時，請搭壓迫點 / 基礎傷害配裝並將暴擊機率精準控在 `100%` 附近（避免溢出成橙暴，也別帶私法套裝）；使用 **近戰濡染** 時，則請搭 **異況超量** + **派系傷害**（`F³`）+ 強制元素架勢，因為連 `0%` 佔比的強制異常都能把全額 DoT 擴散至 `20 m`。

---

## 7. 常見迷思與真相

> [!MYTH]
> **Myth**: 真理腐咒與劇毒鞭笞在投射物武器上都會踩到一樣的隱藏物理面板錯位。
> **Reality**: 只有 **劇毒鞭笞** 會讀取武器本體的隱藏碰撞行為層（`271` 個形態）。**真理腐咒** 讀取的是**投射物的直擊面板**（直擊時與卡面一致，但在如 **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感的範圍爆炸上也會改讀直擊物理）。**元素彈藥** 則直接複製實得命中，完全沒有錯位。

> [!MYTH]
> **Myth**: 投擲出去的[戰刃](https://wfsim.app/weapons/Glaive)也能吃到劇毒鞭笞的 `2×` 近戰倍率。
> **Reality**: 近身揮砍、順劈與震地確實是 `2×`（`60% × 強度`）；空中飛行的**投擲[戰刃](https://wfsim.app/weapons/Glaive)與重擊引爆**一律按遠程命中結算（`1×`、`30% × 強度`），且套用 `33.3/33.3/33.3` 投擲面板。

> [!MYTH]
> **Myth**: 由真理腐咒或即時補給收掉的爆頭擊殺，能幫摘首、激昂瞄具或 Cyte-09 的迴避遁影疊層 / 續時。
> **Reality**: 兩者建構的腳本傷害包都不含弱點命中代理。標準擊殺（**主要無情**、**激昂膛室**）與純頭部部位判定（**Pax Bolt**、**[肆飆](https://wfsim.app/weapons/Perigale)**）會正常記帳，但檢查弱點命中代理的條件（**主要摘首 / 次要摘首**、**激昂瞄具 / 激昂準心**、**迴避遁影**）皆**不會**觸發。

> [!MYTH]
> **Myth**: 武器觸發機率超過 100% 時，真理腐咒能一發掛多層虛空，或把 Devouring Attrition 平方成 `441×`。
> **Reality**: 真理腐咒每次命中只做一次異常判定，上限嚴格為 **1 層虛空異常**；結算瞬間還會屏蔽 **Devouring Attrition**，確保 `21×` 只繼承一次、絕不平方。

> [!MYTH]
> **Myth**: 近戰連打只對輕擊生效，而且第 2 擊會複製異況超量。
> **Reality**: **近戰連打** 支援所有嚴格 **1 階黃暴**（含重擊、投擲[戰刃](https://wfsim.app/weapons/Glaive)、槍刃、**[夸瑟](https://wfsim.app/weapons/Quassus)** 與劍氣），重播的是異況前快照（**`0%` 異況超量**、`F¹` 直傷），且無法觸發劇毒鞭笞、真理腐咒或近戰濡染。

> [!MYTH]
> **Myth**: 佔比為 `0%` 的強制元素異常，透過近戰濡染擴散出去時 DoT 傷害也是 0。
> **Reality**: 它對 `20 m` 鄰近敵人的擴散直傷確實是 `0`，但擴散出的異常依然快照**完整的**主目標命中基底（含 `V₁` 的異況超量、弱點、暴擊，在同派系怪群中達 **`F³`**）。

> [!MYTH]
> **Myth**: 劇毒鞭笞與真理腐咒的元素括號縮放沒有上限。
> **Reality**: 重建括號時，只要任一配裝後傷害通道超過 `15.96875×`（`511/32`），歸一化就會強制封頂並將所有其他通道等比例下縮。

---

## 8. 重點速查總結

| 常見問題 | 精確結論 |
| --- | --- |
| 派系傷害究竟生效幾次？ | 武器命中 `F¹` → 額外段 `F²` → 額外段 DoT **`F³`**（**爆炸觸發的真理腐咒**直擊即可達 `F³`）。 |
| 為何額外段 DoT 往往高於武器自身 DoT？ | 有傷害額外段直接以自身取代 `Modded Base`，把全武器元素 MOD 一併灌入 DoT 基底並疊上 `F³`。 |
| 為何真理腐咒 / 即時補給爆頭尾刀不觸發摘首？ | 腳本額外段不含弱點命中代理，因此依賴弱點代理的檢查（**摘首**、**激昂瞄具**、**迴避遁影**）不會計數。 |
| 劇毒鞭笞、真理腐咒與元素彈藥在投射物上有何差別？ | **劇毒鞭笞** 讀武器隱藏物理（`271` 形態；投擲[戰刃](https://wfsim.app/weapons/Glaive) `1×`）；**真理腐咒** 讀投射物直擊面板（連 AoE 亦然）；**元素彈藥** 直接複製實得量化命中。 |
| 多個元素彈藥能疊加嗎？應感形態下有效嗎？ | **皆否** — 全部 6 種共用 **1 個槽位**（`游絲步法` > `即時補給`/`魔鬼符文`/`霜華`/`胃輕癱` > `偵察佐`），且應感形態停用（**魔鬼符文的射速** 兩邊都保留）。 |
| [鱷神](https://wfsim.app/weapons/Sobek)的酸性彈藥如何與額外段聯動？ | 爆炸本身吃 `F¹`，並在鄰近敵人身上觸發 `F²` 額外段（DoT 為 `F³`）；額外段直擊擊殺可連鎖引爆酸性彈藥，異常擊殺不可（更新 44.1.3）。 |
| 哪個額外段能被爆炸引爆觸發？ | **僅真理腐咒** — 同時支援 `1.5 秒` 單層到期與每名存活 `5 m` 鄰近目標，直達 `F³` 並補回完整武器括號。 |
| 為何近戰連打與近戰濡染表現差異這麼大？ | **近戰連打** 重播異況前快照（`0%` 異況、`F¹`、嚴格 1 階黃暴、零跨段觸發）；**近戰濡染** 將異況後主命中廣播至 `20 m`（`F²` 直傷，連 `0%` 佔比強制異常皆享 `F³` 滿基底 DoT）。 |

## Appendix: Complete Weapon Hidden Physical Panel Index

### Custom Inherited Hidden IPS (49)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [交電步槍](https://wfsim.app/weapons/Alternox) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [交電步槍 Prime](https://wfsim.app/weapons/Alternox_Prime) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [創痍者](https://wfsim.app/weapons/Trumna) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [創痍者 Prime](https://wfsim.app/weapons/Trumna_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [勾瘩 血肢](https://wfsim.app/weapons/Coda_Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [哈帕克](https://wfsim.app/weapons/Harpak) | Base | Primary | 10% / 75% / 15% | 75% / 15% / 10% |
| [噬蛇弩](https://wfsim.app/weapons/Nagantaka) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [噬蛇弩 Prime](https://wfsim.app/weapons/Nagantaka_Prime) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [墓指](https://wfsim.app/weapons/tombfinger_primary) | — | Primary | 72.9% / 0% / 0% | 0% / 50% / 50% |
| [墓指](https://wfsim.app/weapons/tombfinger_secondary) | — | Secondary | 42.5% / 26.6% / 0% | 0% / 50% / 50% |
| [奇葩](https://wfsim.app/weapons/Steflos) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [奇葩 Prime](https://wfsim.app/weapons/Steflos_Prime) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [宰魔](https://wfsim.app/weapons/Zymos) | — | Secondary | 40% / 60% / 0% | 43% / 10% / 47% |
| [巨浪](https://wfsim.app/weapons/Fluctus) | — | Archgun | 20% / 10% / 70% | 10% / 10% / 80% |
| [巴茲火槍](https://wfsim.app/weapons/Buzlok) | Base | Primary | 50% / 40% / 10% | 80% / 15% / 5% |
| [布里斯提卡 Prime](https://wfsim.app/weapons/Ballistica_Prime) | Base | Secondary | 5% / 55% / 40% | 15% / 70% / 15% |
| [悅音 Prime](https://wfsim.app/weapons/Euphona_Prime) | — | Secondary | 90% / 5% / 5% | 10% / 80% / 10% |
| [教條 敵對](https://wfsim.app/weapons/Tenet_Diplos) | Aimed | Secondary | 40% / 32% / 28% | 43% / 10% / 47% |
| [斐獵](https://wfsim.app/weapons/Felarx) | Base | Primary | 20% / 36% / 44% | 28% / 42% / 30% |
| [旋刃飛刀](https://wfsim.app/weapons/Spira) | — | Secondary | 10% / 60% / 30% | 10% / 85% / 5% |
| [暴動－848](https://wfsim.app/weapons/Riot-848) | — | Secondary | 0% / 100% / 0% | 25% / 25% / 50% |
| [栮蓬](https://wfsim.app/weapons/Arbucep) | — | Archgun | 0% / 0% / 0% | 40% / 35% / 25% |
| [棱晶 雙子小精靈](https://wfsim.app/weapons/Prisma_Twin_Gremlins) | — | Secondary | 11% / 47% / 42% | 10% / 70% / 20% |
| [極速電磁步槍](https://wfsim.app/weapons/Velocitus) | — | Archgun | 25% / 25% / 25% | 40% / 35% / 25% |
| [樂銃](https://wfsim.app/weapons/Laetum) | Base | Secondary | 40% / 0% / 60% | 10% / 80% / 10% |
| [毒芽](https://wfsim.app/weapons/Zakti) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [毒芽 Prime](https://wfsim.app/weapons/Zakti_Prime) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [疫囊毒砲](https://wfsim.app/weapons/Bubonico) | Base | Primary | 4.9% / 31.7% / 46.3% | 40% / 35% / 25% |
| [舍杜](https://wfsim.app/weapons/Shedu) | — | Primary | 0% / 0% / 0% | 40% / 35% / 25% |
| [苦痛 德特昂](https://wfsim.app/weapons/Mara_Detron) | — | Secondary | 0% / 0% / 0% | 50% / 25% / 25% |
| [荷骨](https://wfsim.app/weapons/Onos) | — | Secondary | 0% / 100% / 0% | 30% / 70% / 0% |
| [葛拉特勒](https://wfsim.app/weapons/Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [血肢](https://wfsim.app/weapons/Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [諸葛連弩](https://wfsim.app/weapons/Zhuge) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [諸葛連弩 Prime](https://wfsim.app/weapons/Zhuge_Prime) | — | Primary | 20% / 45% / 35% | 15% / 70% / 15% |
| [豪豬](https://wfsim.app/weapons/Hystrix) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |
| [豪豬 Prime](https://wfsim.app/weapons/Hystrix_Prime) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |
| [赤毒 查庫爾](https://wfsim.app/weapons/Kuva_Chakkhurr) | — | Primary | 100% / 0% / 0% | 37% / 29% / 34% |
| [赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [阿利烏雙槍](https://wfsim.app/weapons/Akarius) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [阿利烏雙槍 Prime](https://wfsim.app/weapons/Akarius_Prime) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [阿提卡](https://wfsim.app/weapons/Attica) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [雙子小精靈](https://wfsim.app/weapons/Twin_Gremlins) | — | Secondary | 33.3% / 33.3% / 33.3% | 10% / 70% / 20% |
| [雙角蛇](https://wfsim.app/weapons/Basmu) | — | Primary | 0% / 0% / 0% | 35% / 35% / 30% |
| [雷霆](https://wfsim.app/weapons/Fulmin) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [雷霆 Prime](https://wfsim.app/weapons/Fulmin_Prime) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [馭風](https://wfsim.app/weapons/Aeolak) | Alt-Fire | Primary | 60% / 10% / 30% | 37% / 29% / 34% |
| [魔典](https://wfsim.app/weapons/Grimoire) | Alt-Fire | Secondary | 0% / 0% / 0% | 43% / 10% / 47% |
| [黑鴉 Prime](https://wfsim.app/weapons/Corvas_Prime) | — | Archgun | 44.8% / 0% / 0% | 80% / 10% / 10% |

### Pure Impact (100% / 0% / 0%) (27)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [保障 潘塔](https://wfsim.app/weapons/Secura_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [勾瘩 孢索肢囊](https://wfsim.app/weapons/Coda_Bassocyst) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [噬蛇弩](https://wfsim.app/weapons/Nagantaka) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [噬蛇弩 Prime](https://wfsim.app/weapons/Nagantaka_Prime) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [墓悼者](https://wfsim.app/weapons/Epitaph) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [墓悼者 Prime](https://wfsim.app/weapons/Epitaph_Prime) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [墨銃](https://wfsim.app/weapons/Enkaus) | Alt-Fire | Primary | 0% / 25% / 0% | 100% / 0% / 0% |
| [嫣紅 潘塔](https://wfsim.app/weapons/Carmine_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [安格斯壯](https://wfsim.app/weapons/Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |
| [巴茲火槍](https://wfsim.app/weapons/Buzlok) | Alt-Fire | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [征服榴炮](https://wfsim.app/weapons/Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [惡沸患－8 火星](https://wfsim.app/weapons/EFV-8_Mars) | Charged | Secondary | 26.7% / 73.3% / 0% | 100% / 0% / 0% |
| [拉特昂](https://wfsim.app/weapons/Latron) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [梵魔](https://wfsim.app/weapons/Phenmor) | Incarnon | Primary | 0% / 0% / 57.1% | 100% / 0% / 0% |
| [棱晶 安格斯壯](https://wfsim.app/weapons/Prisma_Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |
| [淨罪者－1](https://wfsim.app/weapons/Purgator_1) | — | Primary | 45% / 55% / 0% | 100% / 0% / 0% |
| [潘塔](https://wfsim.app/weapons/Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [獵豹](https://wfsim.app/weapons/Panthera) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [獵豹 Prime](https://wfsim.app/weapons/Panthera_Prime) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [米特爾](https://wfsim.app/weapons/Miter) | Charged | Primary | 5% / 5% / 90% | 100% / 0% / 0% |
| [蘭卡](https://wfsim.app/weapons/Lanka) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [赤毒 征服榴炮](https://wfsim.app/weapons/Kuva_Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [赤毒 食人女魔](https://wfsim.app/weapons/Kuva_Ogris) | — | Primary | 70% / 30% / 0% | 100% / 0% / 0% |
| [金工火槍](https://wfsim.app/weapons/Vulklok) | — | Companion | 0% / 0% / 0% | 100% / 0% / 0% |
| [食人女魔](https://wfsim.app/weapons/Ogris) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |

### Pure Elemental — 0% Physical (0% / 0% / 0%) (10)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [席多](https://wfsim.app/weapons/Cedo) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [席多 Prime](https://wfsim.app/weapons/Cedo_Prime) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [斐獵](https://wfsim.app/weapons/Felarx) | Incarnon | Primary | 33.3% / 0% / 0% | 0% / 0% / 0% |
| [武使之力](https://wfsim.app/weapons/Battacor) | — | Primary | 0% / 36.4% / 0% | 0% / 0% / 0% |
| [碎裂者](https://wfsim.app/weapons/Astilla) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [碎裂者 Prime](https://wfsim.app/weapons/Astilla_Prime) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [科林斯](https://wfsim.app/weapons/Corinth) | Alt-Fire | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [螯鏢](https://wfsim.app/weapons/Scyotid) | Base | Secondary | 0% / 20% / 0% | 0% / 0% / 0% |
| [阿凡提](https://wfsim.app/weapons/Afentis) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |
| [阿凡提 Prime](https://wfsim.app/weapons/Afentis_Prime) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |

### Pure Slash (0% / 0% / 100%) (2)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [曼多重砲](https://wfsim.app/weapons/Mandonel) | — | Archgun | 0% / 22.2% / 0% | 0% / 0% / 100% |
| [猛毒](https://wfsim.app/weapons/Komorex) | — | Primary | 10% / 42% / 48% | 0% / 0% / 100% |

### Pure Puncture (0% / 100% / 0%) (1)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [哈帕克](https://wfsim.app/weapons/Harpak) | Alt-Fire | Primary | 40% / 50% / 10% | 0% / 100% / 0% |

### Default Equal Thirds (33.3% / 33.3% / 33.3%) (182)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [MK1-帕里斯](https://wfsim.app/weapons/MK1-Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1-帕里斯](https://wfsim.app/weapons/MK1-Paris) | Incarnon | Primary | 16.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [MK1-斯特朗](https://wfsim.app/weapons/MK1-Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [MK1-苦無](https://wfsim.app/weapons/MK1-Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1-苦無](https://wfsim.app/weapons/MK1-Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [交電步槍](https://wfsim.app/weapons/Alternox) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [交電步槍 Prime](https://wfsim.app/weapons/Alternox_Prime) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [保護傘](https://wfsim.app/weapons/Higasa) | — | Primary | 0% / 60% / 40% | 33.3% / 33.3% / 33.3% |
| [保障 錫斯特雙槍](https://wfsim.app/weapons/Secura_Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [元滅](https://wfsim.app/weapons/Nataruk) | — | Primary | 0% / 72% / 28% | 33.3% / 33.3% / 33.3% |
| [冷次弓](https://wfsim.app/weapons/Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [勾瘩 啐沫者](https://wfsim.app/weapons/Coda_Tysis) | — | Secondary | 23.7% / 42.1% / 34.2% | 33.3% / 33.3% / 33.3% |
| [勾瘩 毒孢步槍](https://wfsim.app/weapons/Coda_Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [勾瘩 疫囊毒砲](https://wfsim.app/weapons/Coda_Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [勾瘩 病囊飛刃](https://wfsim.app/weapons/Coda_Pathocyst) | Throw | Melee | 16.5% / 15.2% / 26.9% | 33.3% / 33.3% / 33.3% |
| [原子礦融砲](https://wfsim.app/weapons/Atomos) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [厲風](https://wfsim.app/weapons/Aksondol) | — | Secondary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [史特克](https://wfsim.app/weapons/Stug) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [史特克](https://wfsim.app/weapons/Stug) | Incarnon | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [咖瑪腕甲槍](https://wfsim.app/weapons/Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [哈利卡](https://wfsim.app/weapons/Halikar) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [哈利卡 亡魂](https://wfsim.app/weapons/Halikar_Wraith) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [啐沫者](https://wfsim.app/weapons/Tysis) | — | Secondary | 18.4% / 46.9% / 34.7% | 33.3% / 33.3% / 33.3% |
| [多連穿甲槍](https://wfsim.app/weapons/Multron) | — | Companion | 0% / 100% / 0% | 33.3% / 33.3% / 33.3% |
| [大久和弓](https://wfsim.app/weapons/Daikyu) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [大久和弓 Prime](https://wfsim.app/weapons/Daikyu_Prime) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [如意](https://wfsim.app/weapons/Cinta) | — | Primary | 0% / 80% / 20% | 33.3% / 33.3% / 33.3% |
| [威膽](https://wfsim.app/weapons/Aegrit) | — | Secondary | 50% / 20% / 30% | 33.3% / 33.3% / 33.3% |
| [守望者](https://wfsim.app/weapons/Vectis) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [守望者 Prime](https://wfsim.app/weapons/Vectis_Prime) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [安格斯壯](https://wfsim.app/weapons/Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [布里斯提卡](https://wfsim.app/weapons/Ballistica) | Charged | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [布里斯提卡](https://wfsim.app/weapons/Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [布里斯提卡 Prime](https://wfsim.app/weapons/Ballistica_Prime) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [帕里斯](https://wfsim.app/weapons/Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [帕里斯](https://wfsim.app/weapons/Paris) | Incarnon | Primary | 20.6% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [帕里斯 Prime](https://wfsim.app/weapons/Paris_Prime) | Base | Primary | 2.5% / 80% / 17.5% | 33.3% / 33.3% / 33.3% |
| [帕里斯 Prime](https://wfsim.app/weapons/Paris_Prime) | Incarnon | Primary | 19.2% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [幻離子](https://wfsim.app/weapons/Phantasma) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [德拉](https://wfsim.app/weapons/Dera) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [德拉 破壞者](https://wfsim.app/weapons/Dera_Vandal) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [德特昂](https://wfsim.app/weapons/Detron) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [恐懼](https://wfsim.app/weapons/Dread) | Base | Primary | 5% / 5% / 90% | 33.3% / 33.3% / 33.3% |
| [恐懼](https://wfsim.app/weapons/Dread) | Incarnon | Primary | 25% / 0% / 25% | 33.3% / 33.3% / 33.3% |
| [惡狼戰鎚](https://wfsim.app/weapons/Wolf_Sledge) | Throw | Melee | 51% / 3% / 46% | 33.3% / 33.3% / 33.3% |
| [戰刃](https://wfsim.app/weapons/Glaive) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [戰刃 Prime](https://wfsim.app/weapons/Glaive_Prime) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [捕月](https://wfsim.app/weapons/catchmoon_primary) | — | Primary | 41.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [捕月](https://wfsim.app/weapons/catchmoon_secondary) | — | Secondary | 36.5% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [攀吻西諾斯](https://wfsim.app/weapons/Proboscis_Cernos) | — | Primary | 37% / 11% / 52% | 33.3% / 33.3% / 33.3% |
| [攙孢](https://wfsim.app/weapons/sporelacer_primary) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [攙孢](https://wfsim.app/weapons/sporelacer_secondary) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [教條 使節](https://wfsim.app/weapons/Tenet_Envoy) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [教條 史派瑞](https://wfsim.app/weapons/Tenet_Spirex) | — | Secondary | 33.3% / 16.7% / 0% | 33.3% / 33.3% / 33.3% |
| [教條 德特昂](https://wfsim.app/weapons/Tenet_Detron) | Alt-Fire | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [教條 德特昂](https://wfsim.app/weapons/Tenet_Detron) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [教條 敵對](https://wfsim.app/weapons/Tenet_Diplos) | Base | Secondary | 40% / 32% / 28% | 33.3% / 33.3% / 33.3% |
| [教條 漫射者](https://wfsim.app/weapons/Tenet_Plinx) | Alt-Fire | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [教條 特拉](https://wfsim.app/weapons/Tenet_Tetra) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [教條 特拉](https://wfsim.app/weapons/Tenet_Tetra) | Base | Primary | 22% / 56% / 22% | 33.3% / 33.3% / 33.3% |
| [教條 量子切割器](https://wfsim.app/weapons/Tenet_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [教條 鐵晶磁軌炮](https://wfsim.app/weapons/Tenet_Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [斯特朗](https://wfsim.app/weapons/Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [斯特朗 Prime](https://wfsim.app/weapons/Strun_Prime) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [斯特朗 亡魂](https://wfsim.app/weapons/Strun_Wraith) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [旋刃飛刀 Prime](https://wfsim.app/weapons/Spira_Prime) | — | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [晚禱](https://wfsim.app/weapons/Evensong) | — | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [晶能放射器](https://wfsim.app/weapons/Exergis) | — | Primary | 3.7% / 22.2% / 48.1% | 33.3% / 33.3% / 33.3% |
| [朔風](https://wfsim.app/weapons/Nunchasa) | Alt-Fire | Primary | 0% / 25% / 25% | 33.3% / 33.3% / 33.3% |
| [朔風](https://wfsim.app/weapons/Nunchasa) | Charged | Primary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [梵魔](https://wfsim.app/weapons/Phenmor) | Base | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [棱晶 冷次弓](https://wfsim.app/weapons/Prisma_Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [棱晶 安格斯壯](https://wfsim.app/weapons/Prisma_Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [棱晶 特拉](https://wfsim.app/weapons/Prisma_Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [棱晶 蛇髮女妖](https://wfsim.app/weapons/Prisma_Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [樂銃](https://wfsim.app/weapons/Laetum) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [樞議 咖瑪腕甲槍](https://wfsim.app/weapons/Synoid_Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [樞議 重力奇點擬成槍](https://wfsim.app/weapons/Synoid_Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [殺星](https://wfsim.app/weapons/Kulstar) | — | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [毒刺](https://wfsim.app/weapons/Stinger) | — | Companion | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [毒孢步槍](https://wfsim.app/weapons/Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [氰毒](https://wfsim.app/weapons/Cyanex) | Alt-Fire | Secondary | 4% / 42% / 54% | 33.3% / 33.3% / 33.3% |
| [氰毒](https://wfsim.app/weapons/Cyanex) | Base | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [沙皇](https://wfsim.app/weapons/Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [沙皇](https://wfsim.app/weapons/Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [海爾斯壯](https://wfsim.app/weapons/Helstrum) | — | Companion | 55% / 45% / 0% | 33.3% / 33.3% / 33.3% |
| [漮浦薩](https://wfsim.app/weapons/Kompressa) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [漮浦薩 Prime](https://wfsim.app/weapons/Kompressa_Prime) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [燃焰標槍](https://wfsim.app/weapons/Javlok) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [燃焰標槍](https://wfsim.app/weapons/Javlok) | Base | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [特拉](https://wfsim.app/weapons/Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [獵鷹輪](https://wfsim.app/weapons/Falcor) | Throw | Melee | 8% / 16% / 32% | 33.3% / 33.3% / 33.3% |
| [異融西諾斯](https://wfsim.app/weapons/Mutalist_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [異融量子槍](https://wfsim.app/weapons/Mutalist_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [異融量子槍](https://wfsim.app/weapons/Mutalist_Quanta) | Base | Primary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [疫囊毒砲](https://wfsim.app/weapons/Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [病囊飛刃](https://wfsim.app/weapons/Pathocyst) | Throw | Melee | 17% / 14.9% / 27.1% | 33.3% / 33.3% / 33.3% |
| [禍根](https://wfsim.app/weapons/Scourge) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [禍根 Prime](https://wfsim.app/weapons/Scourge_Prime) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [科林斯 Prime](https://wfsim.app/weapons/Corinth_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [米特爾](https://wfsim.app/weapons/Miter) | Incarnon | Primary | 20% / 10% / 70% | 33.3% / 33.3% / 33.3% |
| [紅隼](https://wfsim.app/weapons/Kestrel) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [紅隼 Prime](https://wfsim.app/weapons/Kestrel_Prime) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [索瑞絲](https://wfsim.app/weapons/Xoris) | Throw | Melee | 20% / 34% / 46% | 33.3% / 33.3% / 33.3% |
| [終極 螺釘步槍](https://wfsim.app/weapons/Telos_Boltor) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [終極 螺釘步槍](https://wfsim.app/weapons/Telos_Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [終極 螺釘雙槍](https://wfsim.app/weapons/Telos_Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [絕望](https://wfsim.app/weapons/Despair) | Base | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [絕望](https://wfsim.app/weapons/Despair) | Incarnon | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [緋紅 布里斯提卡](https://wfsim.app/weapons/Rakta_Ballistica) | Charged | Secondary | 5% / 90% / 5% | 33.3% / 33.3% / 33.3% |
| [緋紅 布里斯提卡](https://wfsim.app/weapons/Rakta_Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [緋紅西諾斯](https://wfsim.app/weapons/Rakta_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [翠雀](https://wfsim.app/weapons/Larkspur) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [聖潔 雷爆信鏢](https://wfsim.app/weapons/Sancti_Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [苦無](https://wfsim.app/weapons/Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [苦無](https://wfsim.app/weapons/Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [葬棺者](https://wfsim.app/weapons/Morgha) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [葬棺者](https://wfsim.app/weapons/Morgha) | Base | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [蘇普拉](https://wfsim.app/weapons/Supra) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [蘇普拉 破壞者](https://wfsim.app/weapons/Supra_Vandal) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [蛇髮女妖](https://wfsim.app/weapons/Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [蛇髮女妖 亡魂](https://wfsim.app/weapons/Gorgon_Wraith) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [螯鏢](https://wfsim.app/weapons/Scyotid) | Semi-Auto | Secondary | 0% / 20% / 0% | 33.3% / 33.3% / 33.3% |
| [螺釘手槍](https://wfsim.app/weapons/Bolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [螺釘步槍](https://wfsim.app/weapons/Boltor) | Base | Primary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [螺釘步槍](https://wfsim.app/weapons/Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [螺釘步槍 Prime](https://wfsim.app/weapons/Boltor_Prime) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [螺釘步槍 Prime](https://wfsim.app/weapons/Boltor_Prime) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [螺釘雙槍](https://wfsim.app/weapons/Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [螺釘雙槍 Prime](https://wfsim.app/weapons/Akbolto_Prime) | — | Secondary | 10% / 86% / 4% | 33.3% / 33.3% / 33.3% |
| [裸鰓刃](https://wfsim.app/weapons/Cerata) | Throw | Melee | 16.4% / 19.4% / 25.9% | 33.3% / 33.3% / 33.3% |
| [西諾斯](https://wfsim.app/weapons/Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [西諾斯 Prime](https://wfsim.app/weapons/Cernos_Prime) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [豪豬](https://wfsim.app/weapons/Hystrix) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪豬](https://wfsim.app/weapons/Hystrix) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪豬](https://wfsim.app/weapons/Hystrix) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪豬 Prime](https://wfsim.app/weapons/Hystrix_Prime) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪豬 Prime](https://wfsim.app/weapons/Hystrix_Prime) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [豪豬 Prime](https://wfsim.app/weapons/Hystrix_Prime) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [赤毒 布拉瑪](https://wfsim.app/weapons/Kuva_Bramma) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [赤毒 沙皇](https://wfsim.app/weapons/Kuva_Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [赤毒 沙皇](https://wfsim.app/weapons/Kuva_Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [赤毒 阿陽加](https://wfsim.app/weapons/Kuva_Ayanga) | — | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [赤毒 預言者](https://wfsim.app/weapons/Kuva_Seer) | — | Secondary | 20% / 52% / 28% | 33.3% / 33.3% / 33.3% |
| [赤毒 龍騎兵](https://wfsim.app/weapons/Kuva_Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [迅發電漿炮](https://wfsim.app/weapons/Acceltra) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [迅發電漿炮 Prime](https://wfsim.app/weapons/Acceltra_Prime) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [重力奇點擬成槍](https://wfsim.app/weapons/Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [量子切割器](https://wfsim.app/weapons/Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [量子切割器 破壞者](https://wfsim.app/weapons/Quanta_Vandal) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [鋼砲步槍](https://wfsim.app/weapons/Stahlta) | Base | Primary | 14% / 32% / 54% | 33.3% / 33.3% / 33.3% |
| [鋼砲步槍](https://wfsim.app/weapons/Stahlta) | Charged | Primary | 20% / 30% / 50% | 33.3% / 33.3% / 33.3% |
| [錫斯特](https://wfsim.app/weapons/Cestra) | Base | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [錫斯特](https://wfsim.app/weapons/Cestra) | Incarnon | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [錫斯特雙槍](https://wfsim.app/weapons/Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [鎮壓者](https://wfsim.app/weapons/Quellor) | Alt-Fire | Primary | 42.9% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [鐵晶磁軌炮](https://wfsim.app/weapons/Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [鑿墓者](https://wfsim.app/weapons/Sepulcrum) | Alt-Fire | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [鑿墓者](https://wfsim.app/weapons/Sepulcrum) | Base | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [阿克里德](https://wfsim.app/weapons/Acrid) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [阿凡提](https://wfsim.app/weapons/Afentis) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [阿凡提 Prime](https://wfsim.app/weapons/Afentis_Prime) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [附肢寄生者](https://wfsim.app/weapons/Paracyst) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [雷克斯](https://wfsim.app/weapons/Lex) | Incarnon | Secondary | 30% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [雷克斯 Prime](https://wfsim.app/weapons/Lex_Prime) | Incarnon | Secondary | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [雷射步槍](https://wfsim.app/weapons/Laser_Rifle) | — | Companion | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [雷射步槍 Prime](https://wfsim.app/weapons/Prime_Laser_Rifle) | — | Companion | 10% / 70% / 20% | 33.3% / 33.3% / 33.3% |
| [雷爆信鏢](https://wfsim.app/weapons/Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [靈樞](https://wfsim.app/weapons/Orvius) | Throw | Melee | 20% / 5% / 75% | 33.3% / 33.3% / 33.3% |
| [靜電能量導引槍](https://wfsim.app/weapons/Staticor) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [頌葬者](https://wfsim.app/weapons/Cortege) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [飛揚](https://wfsim.app/weapons/Hikou) | — | Secondary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [飛揚 Prime](https://wfsim.app/weapons/Hikou_Prime) | — | Secondary | 10% / 85% / 5% | 33.3% / 33.3% / 33.3% |
| [馭風](https://wfsim.app/weapons/Aeolak) | Base | Primary | 25% / 38.3% / 28.3% | 33.3% / 33.3% / 33.3% |
| [高歌](https://wfsim.app/weapons/Cantare) | — | Secondary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [魔典](https://wfsim.app/weapons/Grimoire) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [鷹爪](https://wfsim.app/weapons/Talons) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [齊射玻刃](https://wfsim.app/weapons/Fusilai) | Base | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [齊射玻刃](https://wfsim.app/weapons/Fusilai) | Semi-Auto | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [龍騎兵](https://wfsim.app/weapons/Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |

