> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/ja/mechanics/extra-hits | Simulator: https://wfsim.app/ja/mechanics/extra-hits#extra-hit-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/extra-hits | Reuse: https://wfsim.app/ja/reuse

# 追加ヒットと隠れ物理比率（IPS）

- **概要**: 非致死ヒットの横に**独立した副次ダメージ判定**を追加発生させ、独自のダメージ数値と状態異常抽選を行う
- **勢力倍率の段階**: 武器ヒット **`F¹`** → 追加ヒット **`F²`** → 追加ヒット DoT **`F³`**（**爆発起点の Xata** は直撃で **`F³`** 到達）
- **DoT 基礎の仕様**: ダメージあり追加ヒットは `Modded Base` を置換（**全属性が DoT 基礎に算入**）；`0` ダメージ（**デビリテート**）はトリガー基礎へフォールバック
- **ブラケット参照元**: **Toxic Lash** → 武器の**隠れ IPS**（`271` 形態）· **Xata** → 投射物直撃 · **属性弾薬** → 命中ダメージの直接コピー
- **属性弾薬スロット**: 全 **6** 系統が **1 武器 1 スロット**を競合（`Max > Medium > Low`）；**インカーノン形態**では停止
- **キル帰属の罠**: スクリプト追加ヒットは**弱点ヒットプロキシを持たない** — 止めを刺すと **デッドヘッド**、**Galvanized Scope**、**Evade** が不発


> [!TLDR] 要点まとめ — 追加ヒットのビルドを変える 5 つのルール
> * **勢力ダメージが三重適用（`F³`）される**：追加ヒットは計算済み `F¹` ヒットへもう一度 `F` を掛け（`F²`）、さらに強制 DoT の `Modded Base` を自身で置き換えるため（`F³`）、**Roar＋Primed Bane（`F = 2.55`）で追加ヒット DoT は `16.58×`** になります。しかも銃に積んだ全属性 MOD（冷気や放射線でも）が DoT 基礎に組み込まれます。
> * **Toxic Lash は投射物武器で隠れ物理パネルを参照する**：**271 の武器形態**で武器本体の挙動パネルと投射物カードが食い違います。**[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)**（カードは `100% 衝撃`、隠れ比率は `10/80/10`）に **`+120% 貫通`** を積むとロケット本体は `0%` 増なのに Toxic Lash だけ **`+34.3%`** 伸びます。
> * **Xata's Whisper はヘッドショット二重適用かつ爆発で発動する唯一の追加ヒット**：投射物の直撃パネルを読む（Toxic Lash の隠れ IPS 問題を回避）うえ、半径 5 m の**爆発**起爆すべてに **`F³`**＋武器属性復元付きで発動します。ただし 1 ヒット最大 1 スタックの Void 異常上限あり。
> * **全 6 種の属性弾薬バフは 1 スロットを奪い合い、インカーノン形態では止まる**：**Silken Stride**（`Max`）が **Resupply / Demonium Rune / Sangodae / Gastroparesis**（`Medium`）を上書きし、それらが **[Reconifex](https://wfsim.app/weapons/Reconifex)**（`Low`）を上書きします。いずれもインカーノン形態では無効ですが、**Demonium Rune の `+30% × アビリティ威力` 発射速度**だけはどちらの場面でも残ります。
> * **メレー デュプリケートとメレー インフルエンスは正反対のスナップショットを読む**：**メレー デュプリケート**は CO 適用前スナップショットを再実行（**Condition Overload `0%`**、厳密に Tier-1 黄クリ限定）；**メレー インフルエンス**は CO 適用後の主ヒットを `20 m` へ拡散（割合 `0%` の強制スタンス異常でも **`F³` フル基礎 DoT**）。

## 主な計算式

| 仕様 | 計算式・定数 | 適用範囲と例外 |
| --- | --- | --- |
| **アビリティ追加ヒット** | `ExtraHit = TriggerHit × Share × BracketCorr × SecondPart × F` | `TriggerHit` が `F¹` を持つため追加ヒットは **`F²`**；`SecondPart` を維持するのは **Xata's Whisper** のみ（他は `1×` 固定） |
| **勢力倍率の段階** | `武器ヒット F¹ → 追加ヒット F² → 追加ヒット DoT F³` | `F = 1 + 勢力 MOD + Roar`；**爆発起点の Xata** は Void 直撃時点で **`F³`** 到達 |
| **追加ヒット DoT ティック** | `DoT Tick = 0.5 × ExtraHit × (1 + MatchElem%) × S × F` | ダメージあり追加ヒットは `ModdedBase` を置換；`0` ダメージ（**プライマリ デビリテート**）はトリガー `ModdedBase` へフォールバック（`F³` は維持） |
| **ブラケット参照元** | `Card = 1 + ΣE + Σ(w_card × m_k)` vs `Hidden = 1 + ΣE + Σ(w_hidden × m_k)` | **属性弾薬**はヒットをコピー（`1`）；**Xata** は投射物直撃を参照；**Toxic Lash** は隠れ挙動（`271` 形態）を参照 |
| **メレー デュプリケート** | Tier-1 黄クリで CO 前スナップショット再実行：**`0% CO`**、`F¹` 直撃 / `F²` DoT | クリ・状態異常を再抽選；Toxic Lash、Xata's Whisper、メレー インフルエンスは誘発しない |
| **メレー インフルエンス** | CO 後ホストヒットを `20 m` 拡散：`F₁·F₂` 直撃 / `F₁·F₂²` DoT（同勢力 **`F³`**） | 全 10 種の属性異常を拡散；割合 `0%` の強制異常は直撃 `0` でもフル基礎 DoT |

---

## 1. 全追加ヒットに共通する基本法則

通常の属性付与バフ（**Shock Trooper** など）は武器の MOD 枠へ加算されますが、**追加ヒット（Extra Hit）**は非致死ヒットの横に**別個の副次ダメージ判定**を生成し、独自のダメージ数値と状態異常抽選を行います。

```text
Weapon Hit (F^1, Crit, Part)
  |-- Killing blow --> Stops (no Extra Hit)
  |-- Target survives --> Extra Hit (F^2, inherits Crit, no re-roll)
        * Toxic Lash     -> rebuilds bracket from weapon HIDDEN IPS (271 mismatched modes)
        * Xata's Whisper -> reads PROJECTILE direct panel + 2x weakpoint + triggers off Blast
        * Elemental Ammo -> copies landed quantized hit directly (1 shared slot: Max > Med > Low)
        --> Forced Status DoT uses Extra Hit as Modded Base (all elements enter base + F^3)
```

すべてのアビリティ追加ヒットは次の **5 つの共通法則**に従います：
1. **ヒット単位で個別発動**：マルチショット弾、直撃、爆発、ビームティック、連鎖ホップ、貫通ヒット、跳弾、近接範囲斬撃、スラム衝撃波のすべてが個別に追加ヒットを発生させます。
2. **撃破済みターゲット除外**：トリガーとなる攻撃で敵を倒した場合、追加ヒットは発生しません。
3. **クリティカルは継承のみ、再抽選なし**：アビリティ追加ヒットは計算済みのトリガーヒットに倍率を掛けるため、クリティカル・弱点・`F¹` をそのまま引き継ぎ、クリティカル再抽選や **Devouring Attrition** の二乗化（`21×` が `441×` になること）は起きません。
4. **相互連鎖なし**：**Toxic Lash**、**Xata's Whisper**、**属性弾薬**は互いを誘発せず、併用時はすべて主武器ヒットに対して並列に発動します。
5. **実防御計算を通過**：各追加ヒットはシールド、オーバーガード（Void `×1.5`）、装甲値、ヘルス耐性を通過して軽減されます（毒はシールド貫通）。

### 勢力ダメージ三重適用（F³）の段階

| ダメージ段階 | 指数 | Primed Bane（`+55%`、`F = 1.55`） | Roar（`+100%`）＋Primed Bane（`F = 2.55`） |
| --- | :---: | :---: | :---: |
| 武器の直接ヒット | `F¹` | `1.55×` | `2.55×` |
| 通常の武器 DoT／爆発起爆 | `F²` | `2.40×` | `6.50×` |
| **追加ヒット直撃**（および**メレー インフルエンス**拡散直撃） | **`F²`** | **`2.40×`** | **`6.50×`** |
| **追加ヒット DoT**（および**爆発起点 Xata**／**インフルエンス DoT**） | **`F³`** | **`3.72×`** | **`16.58×`** |

### 状態異常基礎の置換と 0 ダメージ・フォールバック

```text
Extra Hit Damage   = Trigger Hit × Share × Bracket Correction × F       (contains all elements + F²)
Extra Hit DoT Tick = 0.5 × Extra Hit Damage × (1 + MatchElem%) × S × F  (reaches F³)
```

* **すべての属性 MOD が DoT 基礎に算入される**：冷気や放射線 MOD は通常の毒異常を伸ばしませんが、Toxic Lash、Silken Stride、毒 Resupply ではトリガーヒットを増大 → 追加ヒットを増大 → 毒 DoT 基礎を増大させます。
* **一致属性は二重適用**：`+90% 毒` は属性ブラケット経由で追加ヒットを伸ばしたうえで、強制毒 DoT に再び `(1 + 0.90)` を掛けます。
* **0 ダメージ例外（**プライマリ デビリテート**）**：`0%` ダメージ分裂では基礎を置き換えられないため、強制状態異常は**トリガーヒットの `Modded Base`**（属性 MOD 除外）へフォールバックしつつ、**`F³`** はそのまま適用されます。

### キル帰属と弱点キル条件の二分

トドメのキル自体はトリガー武器に帰属しますが、**弱点キル条件は 2 系統に分岐**します：

| キル時発動条件の種類 | 具体例 | Xata／属性弾薬のヘッドショットキル | Toxic Lash キル |
| --- | --- | :---: | :---: |
| **通常武器キル** | **プライマリ マーシレス**、**Galvanized Chamber** | **可** | **可** |
| **弱点ヒットプロキシ・キル** | **プライマリ／セカンダリ デッドヘッド**、**Galvanized Scope / Crosshairs**、**Cyte-09 Evade** | **不可**（弱点ヒットプロキシ無し） | **不可**（胴体固定） |
| **単純頭部部位キル** | **Pax Bolt**、**[Perigale](https://wfsim.app/weapons/Perigale)**、**Tenacious Bond**、Zariman 進化 | **可**（頭部位をコピー） | **不可**（胴体固定） |

> [!BUILD]
> **デッドヘッド**、**Galvanized Scope**、**Cyte-09 Evade** の持続延長に依存するビルドでは、追加ヒットが最後の残りヘルスを削り切った瞬間に **Xata's Whisper** や **Resupply** が弱点キル判定を奪ってしまう点に注意してください。

### 全 11 種の追加ヒット一覧

| 系統 | 名称 | 基礎割合（威力 `100%`） | 属性 | 状態異常 | 弱点 | ブラケット／スナップショット | 爆発起動 | 主な制約 |
| --- | --- | :---: | :---: | :---: | :---: | --- | :---: | --- |
| **挙動再構築** | **Toxic Lash**（Saryn 3） | 銃・グレイブ `30%` · 近接 `60%` | 毒 | **強制** | `1×` | 武器の**隠れ IPS** | 不可 | 近接 `2×`、投擲グレイブ `1×`；遅延セカンダリ射撃リセット |
| **武器パケット** | **Xata's Whisper**（Xaku 1） | `26%` | Void | `1` 回抽選（最大 1） | **`2×`** | 投射物**直撃** | **可（`F³`）** | 5 m 爆発周囲にも発動；`441×` Attrition を抑止 |
| **属性弾薬** | **Silken Stride**（Oraxia 4） | `40%`／壁掴まり `80%` | 毒 | **強制** | `1×` | 命中直接コピー | 不可 | **Max** 優先；プライマリ／セカンダリ＋バッテリー；インカーノン不可 |
| **属性弾薬** | **Resupply**（Cyte-09 2） | `25%`／スナイパー `50%` | 選択（10 種） | **強制** | `1×` | 命中直接コピー | 不可 | **Med** 優先；リロードで消滅；バッテリー／魔導書／インカーノン不可 |
| **属性弾薬** | **Demonium Rune**（Uriel） | `30%`（+`30%` 発射速度） | 火炎 | **強制** | `1×` | 命中直接コピー | 不可 | **Med** 優先；`10 s × 効果時間`；**発射速度はインカーノン＆Oraxia 下でも維持** |
| **属性弾薬** | **Sangodae**（Narin） | `50%`（固定） | 冷気 | **強制** | `1×` | 命中直接コピー | 不可 | **Med** 優先；固定 `15 s`；バッテリー可；インカーノン不可 |
| **属性弾薬** | **Gastroparesis**（Grendel） | `15%–75%`（`5×15%`） | ガス | **強制** | `1×` | 命中直接コピー | 不可 | **Med** 優先；胃内敵数依存（最大 5）；インカーノン不可 |
| **属性弾薬** | **[Reconifex](https://wfsim.app/weapons/Reconifex)** リロード | `25%`（固定） | 火炎 | **強制** | `1×` | 命中直接コピー | 不可 | **Low** 優先（他バフを上書きしない）；リロードで消滅 |
| **0 ダメ分裂** | **プライマリ デビリテート** | `0%` | 構成単一属性 | **強制** | `1×` | トリガー `Modded Base`（`F³`） | 不可 | プライマリアルケイン；複合異常 10 スタックで発動 |
| **近接 #1** | **メレー デュプリケート** | `100%`（Tier-1 クリ） | 同一 | 再抽選 | 継承 | CO 前（`0%` CO、`F¹`/`F²`） | 不可 | ヘビー／グレイブ／衝撃波可；Lash／Xata／インフルエンス不可 |
| **近接 #2** | **メレー インフルエンス** | 属性割合 | 拡散異常 | **強制** | `1×`（`V₁` HS） | CO 後（`F₁·F₂` / `F₁·F₂²`） | 不可 | `20 m` 拡散；割合 `0%` の強制異常でもフル基礎 DoT |

---

## 2. Toxic Lash と隠れ物理パネル


### 基本仕様・近接 2× と投擲グレイブ 1×

**Toxic Lash**（Saryn 3、`20 / 24 / 26 / 30% × 威力`、100% 強制毒、**Spores** 破裂、**Contagion Cloud** 生成）：
1. **近接 `2×` vs 投擲グレイブ `1×`**：直接斬撃・範囲攻撃・スラムは **`2×`（`60% × 威力`）**；空中の**投擲グレイブ飛行ヒットおよびヘビー起爆**は射撃扱いとなり **`1×`（`30% × 威力`）** で精算されます。
2. **胴体 `1×` 固定・状態異常起点は不可**：状態異常由来のダメージはすべて拒否します（**爆発起爆・電気アーク・ガス雲では Toxic Lash は発動しません**）。
3. **常に武器のアクティブ衝撃挙動を参照**：投射物エンティティを見ないため、271 形態におよぶ隠れ IPS 不一致が発生します。
4. **統合後バフは二重適用**：無条件の統合後属性バフ（Lavos の **Valence Formation** など）は主ヒットと Toxic Lash の再構築ブラケットの両方を増幅します。
5. **単一チャネル `+1,596.875%` 上限クランプ**：Xata's Whisper と共通 — いずれか 1 つの MOD 後ダメージチャネルが `15.96875×`（`511/32`）を超えると、正規化により全チャネルが比率維持で縮小されます。

#### 計算証明：30% の Toxic Lash が通常の武器毒異常を上回る理由（威力 100% で +30.2%）

ヒットスキャン武器：基礎 `100`、`+165%` 基礎（`2.65×`）、`+90%` 冷気＋`+90%` 毒（`2.80×`）、`+55%` 勢力（`F = 1.55`）、威力 `100%`（Lash `30%`）、無装甲胴体ヒット：

| 項目 | 計算 | 直撃／ティック | 6 ティック合計 | 勢力倍率 |
| --- | --- | :---: | :---: | :---: |
| MOD 後基礎ダメージ | `100 × 2.65` | `265.0` | — | — |
| 武器直撃 | `265 × 2.80 × 1.55` | **`1,150.1`** | — | `F¹` |
| 通常の武器毒 DoT | `0.5 × 265 × 1.90 × 1.55²` | `604.8` | `3,629.0` | `F²` |
| Toxic Lash 追加ヒット | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | `F²` |
| **Toxic Lash 強制毒 DoT** | `0.5 × 534.8 × 1.90 × 1.55` | **`787.5`** | **`4,724.9`** | **`F³`** |

威力 `200%`（`60%`）なら 1 ティック `1,575.0` に達し、通常毒異常の **`2.6×`** になります。


### 投射物カードと Toxic Lash が食い違う仕組み

* **ヒットスキャンとビーム**は武器本体の衝撃挙動パネルから直接ダメージを与えるため、カード表示と挙動が 100% 一致します。
* **投射物武器**（弓、ランチャー、ボルト、プラズマ銃、投擲セカンダリ、投擲グレイブ）はカード数値・直撃・爆発を別個の**投射物エンティティ**に保持します。使われていない武器本体の衝撃挙動側には**既定の 3 等分テンプレート（`33.3/33.3/33.3`）**や**親テンプレートから継承した比率**が残ります。

```text
Card Bracket       = 1 + ΣElem% + (w_card_I × m_I + w_card_P × m_P + w_card_S × m_S)
Toxic Lash Bracket = 1 + ΣElem% + (w_hidden_I × m_I + w_hidden_P × m_P + w_hidden_S × m_S)
```

属性 MOD（`ΣElem%`）は通常通り機能しますが、**物理 MOD と Riven の IPS 値（`m_k`）は厳密に `w_hidden` で掛かります**。

#### 計算証明：Akarius Prime（+120% 貫通でロケットは 0% 増、Toxic Lash は +34.3% 増）

**[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)** のカードは **`100% 衝撃`** ですが、隠れ衝撃挙動は **`10% 衝撃 / 80% 貫通 / 10% 切断`** です。基礎 `100`、`+180%` 属性（ブラケット `2.80`）、`F = 1.0` の場合：

| 追加 MOD | カードブラケット | ロケット直撃 | 隠れブラケット | Toxic Lash（30%） | 基準比 | Resupply（25%） | 基準比 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| 基準（`+180%` 属性） | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% 衝撃**（**Pummel**） | `4.00` | `400.0`（`+42.9%`） | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% 貫通**（**Bore**） | `2.80` | `280.0`（`+0.0%`） | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% 切断**（**Maim**） | `2.80` | `280.0`（`+0.0%`） | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |


### 隠れパネルの 6 パターン（不一致 271 形態）

| 隠れパターン | 形態数 | 隠れ比率（衝/貫/切） | 代表武器 |
| --- | :---: | :---: | --- |
| **既定 3 等分** | `182` | `33.3 / 33.3 / 33.3` | **[Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime)**、**[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**、**[Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr)**、**[Boltor Prime](https://wfsim.app/weapons/Boltor_Prime)**、**[Laetum](https://wfsim.app/weapons/Laetum)**（インカーノン）、**[Phenmor](https://wfsim.app/weapons/Phenmor)**（通常）、**[Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga)**、**[Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)**（チャージ）、**[Catchmoon](https://wfsim.app/weapons/catchmoon_primary)**、全 13 種の投擲近接／グレイブ |
| **固有継承比率** | `49` | 武器固有 | **[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)**（`10/80/10`）、**[Laetum](https://wfsim.app/weapons/Laetum)** 通常（`10/80/10`）、**[Felarx](https://wfsim.app/weapons/Felarx)** 通常（`28/42/30`）、**[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)**（`75/15/10`）、**[Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr)**（`37/29/34`）、**[Tombfinger](https://wfsim.app/weapons/tombfinger_primary)**（`0/50/50`）、**[Zymos](https://wfsim.app/weapons/Zymos)**（`43/10/47`）、**[Velocitus](https://wfsim.app/weapons/Velocitus)**（`40/35/25`） |
| **純衝撃** | `27` | `100 / 0 / 0` | **[Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris)**、**[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)**、**[Lanka](https://wfsim.app/weapons/Lanka)**、**[Latron Prime](https://wfsim.app/weapons/Latron_Prime)**（インカーノン範囲）、**[Phenmor](https://wfsim.app/weapons/Phenmor)**（インカーノン）、**[Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum)**（インカーノン）、**[Miter](https://wfsim.app/weapons/Miter)**（通常）、**[Coda Bassocyst](https://wfsim.app/weapons/Coda_Bassocyst)**、**[Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime)**（セカンダリ射撃） |
| **純属性（`0%` IPS）** | `10` | `0 / 0 / 0` | **[Astilla Prime](https://wfsim.app/weapons/Astilla_Prime)**、**[Felarx](https://wfsim.app/weapons/Felarx)**（インカーノン）、**[Cedo Prime](https://wfsim.app/weapons/Cedo_Prime)**（セカンダリ射撃）、**[Battacor](https://wfsim.app/weapons/Battacor)**、**[Corinth](https://wfsim.app/weapons/Corinth)**（セカンダリ射撃）、**[Afentis](https://wfsim.app/weapons/Afentis)**（通常）— 物理 MOD 加算 `0%` |
| **純切断** | `2` | `0 / 0 / 100` | **[Komorex](https://wfsim.app/weapons/Komorex)**、**[Mandonel](https://wfsim.app/weapons/Mandonel)**（通常）— 切断 MOD が `100%` 適用 |
| **純貫通** | `1` | `0 / 100 / 0` | **[Harpak](https://wfsim.app/weapons/Harpak)**（セカンダリ射撃ハープーン） |

### 形態切替と遅延セカンダリ射撃のリセット

* **インカーノン／セカンダリ射撃での反転**：**[Felarx](https://wfsim.app/weapons/Felarx)**（`28/42/30` → インカーノン `0/0/0`）· **[Laetum](https://wfsim.app/weapons/Laetum)**（`10/80/10` → `33/33/33`）· **[Phenmor](https://wfsim.app/weapons/Phenmor)**＆**[Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum)**（`33/33/33` → `100% 衝`）· **[Miter](https://wfsim.app/weapons/Miter)**（`100% 衝` → `33/33/33`）· **[Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime)**（毒針 `60/10/30` 対 冷気／火炎／電気 `33/33/33`）· **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)**（`75/15/10` → セカンダリ射撃 `33/33/33`）· **[Aeolak](https://wfsim.app/weapons/Aeolak)**（`33/33/33` → セカンダリ射撃 `37/29/34`）。
* **投擲近接（**[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)**、**[Xoris](https://wfsim.app/weapons/Xoris)**、**[Wolf Sledge](https://wfsim.app/weapons/Wolf_Sledge)**）**：斬撃はカード IPS＋`2×` Lash；投擲／起爆は `33/33/33`＋`1×` Lash へ切替。
* **遅延セカンダリ射撃（**[Tenet Plinx](https://wfsim.app/weapons/Tenet_Plinx)**、**[Bubonico](https://wfsim.app/weapons/Bubonico) / [Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico)**）**：グレネードやボルテックスの爆発前にアクティブ挙動がプライマリ射撃へ戻るため、Toxic Lash はプライマリ射撃のパネルで評価されます。
* **地上アークガン**：重火器テーブルが基本挙動を上書きします（例：**[Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga)** は `80% 切断` から `33/33/33` へ変化）。

---

## 3. Xata's Whisper：武器帰属パケットと爆発 F³

### 弱点二重適用・Void 1 スタック上限・Devouring Attrition 保護

**Xata's Whisper**（Xaku 1、`20 / 22 / 24 / 26% × 威力` Void、アークウイング宙域では半減）は武器に紐づく完全なダメージパケットを構築します：
1. **弱点・ヘッドショットを二重適用する唯一の追加ヒット**：基礎 `1,000` の `3×` ヘッドショット、`F = 1.55`（直撃 `4,650`）に対し、Toxic Lash（`30%`、胴 `1×`）は `2,162.3` なのに対し、Xata（`26%`、2 回目の `3×` 頭）は **`5,621.9`（`2.60×` 大きい）** を出します。
2. **単一状態異常判定・最大 1 Void スタック**：状態異常確率 `400%` でも Xata が付与できる Void 異常は 1 ヒット最大 1 スタックです。
3. **Devouring Attrition 保護**：Xata 実行中は非クリ `21×` を抑止するため `441×` に二乗されません。加算クリティカル率（**アルケイン アベンジャー**、貫通異常）で Xata がクリティカルする場合も基礎クリ倍率は `1.0×` のため、ダメージが伸びるのは **Tenacious Bond**（`+1.2×`）や**冷気**などの加算クリ倍率があるときだけです。
4. **Helminth スロット順**：Xata と Toxic Lash は相互に打ち消し合いつつアビリティスロット順で処理されます（`Slot 1/2` の Xata は `Slot 3` の Lash より先、`Slot 4` の Xata は後）。

### 投射物の直撃パネル分岐

* **ヒットスキャン・ビーム・近接**：武器のアクティブ衝撃挙動を参照（Toxic Lash と同一）。
* **投射物武器**：**投射物の直撃パネルのみ**を参照します — 直撃時の隠れ IPS 不一致を避けられる一方、**範囲爆発でも直撃パネルを参照**します。例：**[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** インカーノンの範囲爆発は `70 貫通 + 70 火炎` ですが直撃パネルは `100% 衝撃` のため、範囲爆発の Xata に対して `+120% 衝撃` は `2.2×` に効き、`+120% 貫通` は `0%` です。武器への固定追加ダメージは正の基礎チャネルへ均等配分されます。

### 爆発起爆シナジー（半径 5 m 周囲への F³）

**爆発**起爆は属性 MOD なし（`bracket = 1`）ですでに **`F²`** を持ちます。Toxic Lash と属性弾薬は異常由来ダメージを拒否するため、**爆発起爆で発動するのは Xata's Whisper のみ** — そこに **`F³`** を上乗せしつつ**武器の属性・物理ブラケットを丸ごと復元**します：
* **`1.5 s` 単スタック満了**：生存ホストに対し満了スタックごとに Xata を 1 回発動（`0.30 × Modded Base × F²`）。
* **10 スタック到達または撃破時の半径 `5 m` 爆発範囲**：`5 m` 以内の生存している周囲の敵すべてが集約爆発ヒット（`3.0 × Σbases × F²`）を受け、**`F³`＋フル武器ブラケット付きの Xata を 1 回誘発**します。

#### 計算証明：10 スタック爆発起点の 26% Xata が爆発本体を上回る（+13%）

MOD 後基礎 `265`（`100`＋`+165%`）、`+180%` 属性（`2.80×`）、`+55%` 勢力（`F = 1.55`）、威力 `100%`（Xata `26%`）：
```text
10-Stack Blast AoE on 5 m neighbor (F², no elem)     = 3.0 × 265 × 1.55²            = 1,910.0
Xata's Whisper on that neighbor (F³ + 2.80× bracket) = 1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2
```
この `26%` Void ヒット単発（`2,155.2`）だけで 10 スタック爆発本体（`1,910.0`）を **13%** 上回り、通常胴撃ち起点の Xata（`463.5`）の **`4.65×`** に達します。さらに Void バブルを生成して後続弾を敵集団へ吸い込みます。


---

## 4. 属性弾薬ファミリー（全 6 系統）

**Silken Stride**（Oraxia 4）、**Resupply**（Cyte-09 2）、**Demonium Rune**（Uriel パッシブ）、**Sangodae**（Narin パッシブ）、**Gastroparesis**（Grendel 増強）、**[Reconifex](https://wfsim.app/weapons/Reconifex)** アクティブリロードはすべて**単一の共通属性弾薬ハンドラー**を通過し、**1 銃につき 1 スロット**を競合します（デュヴィリ布告や Yuvan Peak の冷気 `50%` Iceblade of Narin Blessing も同一スロット）。

### 共通の直接コピー処理と 1/32 量子化

1. **着弾ヒットを直接コピー（隠れ IPS 不一致ゼロ）**：ヒットの物理／属性／Void／Tau チャネル割合を `1/32` 刻み（`0.03125` 単位）で量子化して合算します（フィニッシャー／シネマティックは除外）。3 等分武器（`33.3% × 3`）では各チャネルが `11/32` になり合計 `33/32 = 1.03125` — 無償の **`+3.125%`** ボーナスが生じます。
2. **100% 強制状態異常と `F² / F³` 段階**：武器の全属性 MOD を DoT 基礎へ取り込みます（**Gastroparesis** のガスでは全武器属性が `75%` 追加ヒット基礎に入り、外側のガスティックは **Leaded Gas** のような純ガス倍率のみ参照）。
3. **弱点 `1×` 固定＆クリティカル完全不可**：Warframe の加算クリティカルバフでも属性弾薬はクリティカルしません。
4. **通常形態のプライマリ／セカンダリ銃器のみ**：**インカーノン形態**では停止（通常形態では有効）；近接、アークガン、爆発起爆、スクリプト追加ヒットは対象外（Toxic Lash と Xata は勝った属性弾薬バフと並列稼働）。
5. **弱点ヒットプロキシ無し**：トドメを刺してもデッドヘッド、Galvanized Scope / Crosshairs、Cyte-09 Evade は発動しません。

### 全 6 系統マトリクスと優先度（`Max > Medium > Low`）

1 丁の銃で同時有効になる属性弾薬バフは **1 つだけ**で、優先層（`Max > Medium > Low`、`Medium` 同士は最終割合が高い方）で決まります。上位バフが切れると下位バフが自動復帰します：

| 項目 | **Silken Stride**（Oraxia 4） | **Resupply**（Cyte-09 2） | **Demonium Rune**（Uriel） | **Sangodae**（Narin） | **Gastroparesis**（Grendel） | **[Reconifex](https://wfsim.app/weapons/Reconifex)** リロード |
| --- | --- | --- | --- | --- | --- | --- |
| **属性** | **毒** | 選択式（**10 種**） | **火炎**（＋発射速度） | **冷気** | **ガス** | **火炎** |
| **基礎割合** | `40%`（壁掴まり `80%`） | `25%`（スナイパー／**[Neutralizer](https://wfsim.app/weapons/Neutralizer)** `50%`） | `30%`（+`30%` 発射速度） | 固定 `50%` | `15%`/体（5 体で `75%`） | 固定 `25%` |
| **アビリティ威力適用** | **あり** | **あり**（発動時スナップショット） | **あり**（移植時 `100%`） | **なし**（`15 s` 固定） | **なし**（ランク × 胃内数） | **なし** |
| **分隊共有** | 自身のみ | **分隊**（パック 2 個） | **分隊**（`10 s × 効果時間`） | 自身／クライアントルーン | 自身のみ | 自身のみ |
| **バッテリー＆魔導書** | **可** | **不可**（**[Nataruk](https://wfsim.app/weapons/Nataruk)**、**[Fulmin](https://wfsim.app/weapons/Fulmin)**、**[Shedu](https://wfsim.app/weapons/Shedu)**、**[Bubonico](https://wfsim.app/weapons/Bubonico)**、**[Cycron](https://wfsim.app/weapons/Cycron)**、**[Plinx](https://wfsim.app/weapons/Plinx)**、**[Basmu](https://wfsim.app/weapons/Basmu)**、**[Flux Rifle](https://wfsim.app/weapons/Flux_Rifle)**、**Pax Charge**、**[Grimoire](https://wfsim.app/weapons/Grimoire)**） | **可** | **可** | **可** | 該当なし |
| **インカーノン形態** | **不可** | **不可** | **不可**（**発射速度は維持**） | **不可** | **不可** | 該当なし |
| **リロードで消滅** | いいえ | **はい** | いいえ | いいえ | いいえ（胃内 > 0 の間） | **はい** |
| **スロット優先度** | **Max（`1位`）** | Medium（`2位`） | Medium（`2位`） | Medium（`2位`） | Medium（`2位`） | **Low（`3位`）** |

* **Uriel の分離バフ**：**Demonium Rune** の `+30% × 威力` 発射速度は別個の通常発射速度バフ（発射速度 MOD と加算）であるため、**インカーノン形態**でも **Silken Stride** が属性弾薬スロットを上書きしている間でも有効のまま残ります。
* **Resupply と非バッテリー弓**：弾薬を消費する弓（**[Dread](https://wfsim.app/weapons/Dread)**、**[Cinta](https://wfsim.app/weapons/Cinta)**、**[Paris Prime](https://wfsim.app/weapons/Paris_Prime)**）や **[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)** は Resupply の対象ですが、バッテリー扱いである **[Nataruk](https://wfsim.app/weapons/Nataruk)** や **Pax Charge** 付き Kitgun は対象外です。

### Acid Shells と死体爆破連鎖（`F¹ → F² → F³`）

**[Sobek](https://wfsim.app/weapons/Sobek) / [Kuva Sobek](https://wfsim.app/weapons/Kuva_Sobek)** の **Acid Shells** は撃破した敵を半径 `10 m` で爆破し、`腐食 450 + 敵基礎最大ヘルス 45% の爆発`（線形減衰、クリ `0%`、異常 `0%`）を与えます。この爆発は武器帰属のため：
1. **爆発が `F¹`、追加ヒットが `F²`、追加ヒット DoT が `F³`**：生存している周囲の敵に対し、`最大ヘルス 45%` 爆発を起点として **Xata's Whisper**、**Toxic Lash**、有効な**属性弾薬**がそのまま発動します。
2. **追加ヒット直撃キルは連鎖するが、状態異常キルは連鎖しない（Update 44.1.3）**：爆発直撃または追加ヒット直撃で倒した敵は即座に次の Acid Shells を誘爆しますが、Acid Shells 由来の追加ヒットが付けた状態異常／DoT で後から倒れた場合は Acid Shells が再誘爆しません。

---

## 5. 0 ダメージ異常分裂：プライマリ デビリテート vs セカンダリ エンカンバー

複合状態異常が **10 スタック**溜まったターゲットに対し、**プライマリ デビリテート**は **`0%` ダメージ追加ヒット**を発生させ、構成要素となる単一属性のどちらか 1 つをランダム強制付与します（`50/50`、複合スタックは消費しない）：

| 10 スタック複合異常 | `50/50` 分裂先の単一属性 |
| --- | :---: |
| **爆発** / **放射線** / **ガス** | 火炎または冷気 · 火炎または電気 · 火炎または毒 |
| **磁気** / **感染** / **腐食** | 冷気または電気 · 冷気または毒 · 電気または毒 |

* **`0` ダメージ基礎フォールバック＋`F³`**：トリガーヒットの `Modded Base`（属性 MOD 除外）を参照しつつ、**`F³`** はそのまま適用されます。
* **命中部位を破棄**：頭／弱点部位をコピーしない新規パケットを構築します（**セカンダリ エンカンバー**は既存パケットを書き換えるため命中部位を保持）。
* **コールバック単位で重複排除**：1 回のヒットで複数の対象複合異常が同じ単一属性を引いても、その属性は最大 1 スタックのみ付与されます（異なる属性を引いた場合は同時付与）。

---

## 6. 近接追加ヒットアルケイン：2 種類のスナップショット分岐

**メレー デュプリケート**と**メレー インフルエンス**は、近接スイングの**異なる 2 時点のスナップショット**を取得するため鏡合わせのように正反対の挙動を示します：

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

### メレー デュプリケート：Tier-1 黄クリ再実行と 0% CO
ランク 5（発動率 `100%`）時、**厳密な Tier-1 黄色クリティカル**で攻撃をもう 1 回再実行します：
1. **全クリバフ適用後の厳格な Tier-1 判定**：非クリおよびオレンジ／赤クリ（`Tier ≥ 2`）は対象外。**Blood Rush**、**Wrathful Advance**、**アルケイン アベンジャー**、**貫通異常**（`+5%–+25%`）、**Vigilante** ティア上昇はすべて判定*前*に解決されます（Vigilante で黄→橙へ昇格すると発動不可）。
2. **幅広い対象攻撃**：通常攻撃、ヘビー攻撃、**投擲グレイブのバウンド＆ヘビー起爆**、ガンブレード射撃、**[Quassus](https://wfsim.app/weapons/Quassus)** ダガー、近接エネルギー波（**[Exalted Blade](https://wfsim.app/weapons/Exalted_Blade)**、**[Desert Wind](https://wfsim.app/weapons/Desert_Wind)**、**[Syam](https://wfsim.app/weapons/Syam)**、**[Corufell](https://wfsim.app/weapons/Corufell)**、**[Hate](https://wfsim.app/weapons/Hate)** インカーノン）に対応。スラム範囲波（基礎クリ `0%`）は加算クリバフが必要。
3. **2 段目は Condition Overload `0%`**：Step 1 前のスナップショットを DoT 種別ヒットとして再実行するため Condition Overload をスキップします（Pressure Point、スタンス／ヘビー倍率、フォロースルー、弱点は維持）。
4. **勢力 1 回（`F¹`/`F²`）・相互誘発なし**：クリティカルと状態異常を再抽選、コンボ加算 `+0`、**Shattering Impact** は再発動、そして **Toxic Lash、Xata's Whisper、メレー インフルエンス、自身の再帰発動は一切誘発しません**。

### メレー インフルエンス：CO 後スナップショット、0% 割合異常、F³ 拡散
近接の電気状態異常時に `20%` の確率で **`18 s`・半径 `20 m`** の拡散ウィンドウを開きます（LoS 無視；効果中の再更新不可）：
1. **全 10 種の属性異常を拡散**（スタンス／ヘビーの強制属性異常も含む）。物理 IPS、Void、リフト、および全スクリプト追加ヒット異常（Toxic Lash、Xata、属性弾薬）は起動も拡散もしません。
2. **主ターゲット `V₁` の倍率を 1 回焼き付け（`B₁`）**：`V₁` の Condition Overload、近接ヘッドショット（`3×`）、クリティカル、`F₁` が `B₁` に固定されます。周囲の敵 `V₂` は CO 再計算・クリ再抽選なしの胴体 `1×` ヒットを受けます。
3. **割合 `0%` の強制異常でもフル基礎 DoT が拡散する**：
   ```text
   Spread Direct = (B₁ × F₂) × element share         (F₁·F₂ = F² same faction; 0 if share is 0%)
   Spread DoT    = snapshots full (B₁ × F₂), ticks × F₂  (ignores share; F₁·F₂² = F³ same faction)
   ```

> [!BUILD]
> **メレー デュプリケート**は Pressure Point 系基礎ダメージ構成＋クリ率 `100%` 付近調整（オレンジクリ超過と Vigilante セット回避）で組み、**メレー インフルエンス**は **Condition Overload**＋**勢力**（`F³`）＋強制属性スタンスと組み合わせましょう。割合 `0%` の強制異常でも `20 m` 全域へフル威力の DoT を拡散できます。

---

## 7. よくある誤解と真実

> [!MYTH]
> **Myth**: Xata's Whisper と Toxic Lash は、投射物武器で同じ隠れ物理パネル不一致を起こす。
> **Reality**: 武器本体の隠れ衝撃挙動を読むのは **Toxic Lash**（`271` 形態）だけです。**Xata's Whisper** は**投射物の直撃パネル**を参照する（直撃は一致、ただし **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** インカーノン等の範囲爆発でも直撃 IPS を参照）のに対し、**属性弾薬**は着弾ヒットを直接コピーするため不一致ゼロです。

> [!MYTH]
> **Myth**: 投擲グレイブにも Toxic Lash の近接 `2×` 倍率が乗る。
> **Reality**: 直接斬撃・範囲攻撃・スラムは `2×`（`60% × 威力`）ですが、空中の**投擲グレイブ飛行ヒットとヘビー起爆**は射撃扱い（`1×`、`30% × 威力`）になり、投擲パネル `33.3/33.3/33.3` を参照します。

> [!MYTH]
> **Myth**: Xata's Whisper や Resupply でヘッドショットキルすれば、デッドヘッド、Galvanized Scope、Cyte-09 の Evade が溜まる。
> **Reality**: どちらも弱点ヒットプロキシを持たないスクリプトパケットを生成します。通常キル（**マーシレス**、**Galvanized Chamber**）や単純頭部部位判定（**Pax Bolt**、**[Perigale](https://wfsim.app/weapons/Perigale)**）は正常に加算されますが、弱点ヒットプロキシを要求する条件（**デッドヘッド**、**Galvanized Scope / Crosshairs**、**Evade**）は加算されません。

> [!MYTH]
> **Myth**: 状態異常確率 100% 超の Xata's Whisper は複数の Void 異常を同時付与したり、Devouring Attrition を `441×` に二乗したりする。
> **Reality**: Xata の状態異常判定は 1 回で **1 ヒット最大 1 Void スタック**に制限されており、実行中は **Devouring Attrition** を抑止するため `21×` は 1 回継承されるだけで二乗されません。

> [!MYTH]
> **Myth**: メレー デュプリケートは通常攻撃専用で、2 段目にも Condition Overload が乗る。
> **Reality**: **メレー デュプリケート**は厳密な **Tier-1 黄クリ**であればヘビー攻撃・投擲グレイブ・ガンブレード・**[Quassus](https://wfsim.app/weapons/Quassus)**・エネルギー波でも発動し、CO 適用前スナップショット（**Condition Overload `0%`**、`F¹` 直撃）を再実行します。また Toxic Lash、Xata、インフルエンスは誘発しません。

> [!MYTH]
> **Myth**: 属性割合 `0%` の強制異常をメレー インフルエンスで拡散すると DoT も 0 になる。
> **Reality**: `20 m` 内の周囲への拡散直撃ダメージは `0` ですが、拡散された異常は主ターゲットの**フル**基礎ヒット（`V₁` の CO・弱点・クリティカル、同勢力集団なら **`F³`**）をスナップショットします。

> [!MYTH]
> **Myth**: Toxic Lash や Xata's Whisper の属性ブラケット倍率に上限はない。
> **Reality**: ブラケット再構築時にいずれか 1 つの MOD 後ダメージチャネルが `15.96875×`（`511/32`）を超えると、正規化によって上限クランプされ他チャネルも比例縮小されます。

---

## 8. クイックリファレンスまとめ

| 疑問 | 結論 |
| --- | --- |
| 勢力ダメージは何回掛かるか？ | 武器ヒット `F¹` → 追加ヒット `F²` → 追加ヒット DoT **`F³`**（**爆発起点 Xata** は直撃で `F³`）。 |
| なぜ追加ヒット DoT は通常の武器 DoT より強いのか？ | ダメージあり追加ヒットは `Modded Base` を自身で置き換えるため、全属性 MOD が DoT 基礎に入り、さらに `F³` が掛かるため。 |
| なぜ Xata／Resupply のヘッドショットキルでデッドヘッドが発動しないのか？ | スクリプト追加ヒットは弱点ヒットプロキシを持たないため、ヒットプロキシ型弱点判定（**デッドヘッド**、**Galvanized Scope**、**Evade**）に計上されない。 |
| 投射物武器での Toxic Lash・Xata・属性弾薬の違いは？ | **Toxic Lash** は隠れ武器 IPS（`271` 形態；投擲グレイブ `1×`）；**Xata** は投射物直撃パネル（範囲爆発でも）；**属性弾薬**は量子化済み着弾ヒットを直接コピー。 |
| 複数の属性弾薬バフは重複するか？インカーノンで使えるか？ | **不可** — 全 6 系統が **1 スロット**を共有（`Silken Stride` > `Resupply`/`Demonium`/`Sangodae`/`Gastroparesis` > `Reconifex`）し、インカーノン形態では停止（**Demonium Rune の発射速度**だけは両方維持）。 |
| [Sobek](https://wfsim.app/weapons/Sobek) の Acid Shells と追加ヒットの連携は？ | 爆発が `F¹` で周囲に追加ヒット `F²`（DoT `F³`）を誘発；直撃追加ヒットキルは Acid Shells を連鎖させるが、状態異常キルは連鎖しない（Update 44.1.3）。 |
| 爆発起爆で発動する追加ヒットはどれか？ | **Xata's Whisper のみ** — `1.5 s` 単スタック満了と `5 m` 範囲内の全生存周囲敵に対し、`F³`＋武器ブラケット復元付きで発動。 |
| メレー デュプリケートとメレー インフルエンスの挙動差の理由は？ | **デュプリケート**は CO 前を再実行（`0%` CO、`F¹`、Tier-1 黄クリ限定、相互誘発なし）；**インフルエンス**は CO 後を `20 m` 拡散（`F²` 直撃、割合 `0%` 強制異常でも `F³` フル基礎 DoT）。 |

## Appendix: Complete Weapon Hidden Physical Panel Index

### Custom Inherited Hidden IPS (49)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Aeolak](https://wfsim.app/weapons/Aeolak) | Alt-Fire | Primary | 60% / 10% / 30% | 37% / 29% / 34% |
| [Akarius](https://wfsim.app/weapons/Akarius) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [Alternox](https://wfsim.app/weapons/Alternox) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [Arbucep](https://wfsim.app/weapons/Arbucep) | — | Archgun | 0% / 0% / 0% | 40% / 35% / 25% |
| [Attica](https://wfsim.app/weapons/Attica) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime) | Base | Secondary | 5% / 55% / 40% | 15% / 70% / 15% |
| [Basmu](https://wfsim.app/weapons/Basmu) | — | Primary | 0% / 0% / 0% | 35% / 35% / 30% |
| [Bubonico](https://wfsim.app/weapons/Bubonico) | Base | Primary | 4.9% / 31.7% / 46.3% | 40% / 35% / 25% |
| [Buzlok](https://wfsim.app/weapons/Buzlok) | Base | Primary | 50% / 40% / 10% | 80% / 15% / 5% |
| [Coda Hema](https://wfsim.app/weapons/Coda_Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [Corvas Prime](https://wfsim.app/weapons/Corvas_Prime) | — | Archgun | 44.8% / 0% / 0% | 80% / 10% / 10% |
| [Euphona Prime](https://wfsim.app/weapons/Euphona_Prime) | — | Secondary | 90% / 5% / 5% | 10% / 80% / 10% |
| [Felarx](https://wfsim.app/weapons/Felarx) | Base | Primary | 20% / 36% / 44% | 28% / 42% / 30% |
| [Fluctus](https://wfsim.app/weapons/Fluctus) | — | Archgun | 20% / 10% / 70% | 10% / 10% / 80% |
| [Fulmin](https://wfsim.app/weapons/Fulmin) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [Fulmin Prime](https://wfsim.app/weapons/Fulmin_Prime) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [Grattler](https://wfsim.app/weapons/Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [Grimoire](https://wfsim.app/weapons/Grimoire) | Alt-Fire | Secondary | 0% / 0% / 0% | 43% / 10% / 47% |
| [Harpak](https://wfsim.app/weapons/Harpak) | Base | Primary | 10% / 75% / 15% | 75% / 15% / 10% |
| [Hema](https://wfsim.app/weapons/Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |
| [Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr) | — | Primary | 100% / 0% / 0% | 37% / 29% / 34% |
| [Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [Laetum](https://wfsim.app/weapons/Laetum) | Base | Secondary | 40% / 0% / 60% | 10% / 80% / 10% |
| [Mara Detron](https://wfsim.app/weapons/Mara_Detron) | — | Secondary | 0% / 0% / 0% | 50% / 25% / 25% |
| [Nagantaka](https://wfsim.app/weapons/Nagantaka) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [Onos](https://wfsim.app/weapons/Onos) | — | Secondary | 0% / 100% / 0% | 30% / 70% / 0% |
| [Prisma Twin Gremlins](https://wfsim.app/weapons/Prisma_Twin_Gremlins) | — | Secondary | 11% / 47% / 42% | 10% / 70% / 20% |
| [Riot-848](https://wfsim.app/weapons/Riot-848) | — | Secondary | 0% / 100% / 0% | 25% / 25% / 50% |
| [Shedu](https://wfsim.app/weapons/Shedu) | — | Primary | 0% / 0% / 0% | 40% / 35% / 25% |
| [Spira](https://wfsim.app/weapons/Spira) | — | Secondary | 10% / 60% / 30% | 10% / 85% / 5% |
| [Steflos](https://wfsim.app/weapons/Steflos) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [Steflos Prime](https://wfsim.app/weapons/Steflos_Prime) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [Tenet Diplos](https://wfsim.app/weapons/Tenet_Diplos) | Aimed | Secondary | 40% / 32% / 28% | 43% / 10% / 47% |
| [Tombfinger](https://wfsim.app/weapons/tombfinger_primary) | — | Primary | 72.9% / 0% / 0% | 0% / 50% / 50% |
| [Tombfinger](https://wfsim.app/weapons/tombfinger_secondary) | — | Secondary | 42.5% / 26.6% / 0% | 0% / 50% / 50% |
| [Trumna](https://wfsim.app/weapons/Trumna) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [Trumna Prime](https://wfsim.app/weapons/Trumna_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [Twin Gremlins](https://wfsim.app/weapons/Twin_Gremlins) | — | Secondary | 33.3% / 33.3% / 33.3% | 10% / 70% / 20% |
| [Velocitus](https://wfsim.app/weapons/Velocitus) | — | Archgun | 25% / 25% / 25% | 40% / 35% / 25% |
| [Zakti](https://wfsim.app/weapons/Zakti) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [Zakti Prime](https://wfsim.app/weapons/Zakti_Prime) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [Zhuge](https://wfsim.app/weapons/Zhuge) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [Zhuge Prime](https://wfsim.app/weapons/Zhuge_Prime) | — | Primary | 20% / 45% / 35% | 15% / 70% / 15% |
| [Zymos](https://wfsim.app/weapons/Zymos) | — | Secondary | 40% / 60% / 0% | 43% / 10% / 47% |

### Pure Impact (100% / 0% / 0%) (27)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Angstrum](https://wfsim.app/weapons/Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Buzlok](https://wfsim.app/weapons/Buzlok) | Alt-Fire | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [Carmine Penta](https://wfsim.app/weapons/Carmine_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Coda Bassocyst](https://wfsim.app/weapons/Coda_Bassocyst) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [EFV-8 Mars](https://wfsim.app/weapons/EFV-8_Mars) | Charged | Secondary | 26.7% / 73.3% / 0% | 100% / 0% / 0% |
| [Enkaus](https://wfsim.app/weapons/Enkaus) | Alt-Fire | Primary | 0% / 25% / 0% | 100% / 0% / 0% |
| [Epitaph](https://wfsim.app/weapons/Epitaph) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris) | — | Primary | 70% / 30% / 0% | 100% / 0% / 0% |
| [Kuva Tonkor](https://wfsim.app/weapons/Kuva_Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [Lanka](https://wfsim.app/weapons/Lanka) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Latron](https://wfsim.app/weapons/Latron) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [Latron Prime](https://wfsim.app/weapons/Latron_Prime) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [Latron Wraith](https://wfsim.app/weapons/Latron_Wraith) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [Miter](https://wfsim.app/weapons/Miter) | Charged | Primary | 5% / 5% / 90% | 100% / 0% / 0% |
| [Nagantaka](https://wfsim.app/weapons/Nagantaka) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [Ogris](https://wfsim.app/weapons/Ogris) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Panthera](https://wfsim.app/weapons/Panthera) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [Penta](https://wfsim.app/weapons/Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Phenmor](https://wfsim.app/weapons/Phenmor) | Incarnon | Primary | 0% / 0% / 57.1% | 100% / 0% / 0% |
| [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Purgator 1](https://wfsim.app/weapons/Purgator_1) | — | Primary | 45% / 55% / 0% | 100% / 0% / 0% |
| [Secura Penta](https://wfsim.app/weapons/Secura_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Tonkor](https://wfsim.app/weapons/Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [Vulklok](https://wfsim.app/weapons/Vulklok) | — | Companion | 0% / 0% / 0% | 100% / 0% / 0% |

### Pure Elemental — 0% Physical (0% / 0% / 0%) (10)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Afentis](https://wfsim.app/weapons/Afentis) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |
| [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |
| [Astilla](https://wfsim.app/weapons/Astilla) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [Astilla Prime](https://wfsim.app/weapons/Astilla_Prime) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [Battacor](https://wfsim.app/weapons/Battacor) | — | Primary | 0% / 36.4% / 0% | 0% / 0% / 0% |
| [Cedo](https://wfsim.app/weapons/Cedo) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [Cedo Prime](https://wfsim.app/weapons/Cedo_Prime) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [Corinth](https://wfsim.app/weapons/Corinth) | Alt-Fire | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [Felarx](https://wfsim.app/weapons/Felarx) | Incarnon | Primary | 33.3% / 0% / 0% | 0% / 0% / 0% |
| [Scyotid](https://wfsim.app/weapons/Scyotid) | Base | Secondary | 0% / 20% / 0% | 0% / 0% / 0% |

### Pure Slash (0% / 0% / 100%) (2)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Komorex](https://wfsim.app/weapons/Komorex) | — | Primary | 10% / 42% / 48% | 0% / 0% / 100% |
| [Mandonel](https://wfsim.app/weapons/Mandonel) | — | Archgun | 0% / 22.2% / 0% | 0% / 0% / 100% |

### Pure Puncture (0% / 100% / 0%) (1)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Harpak](https://wfsim.app/weapons/Harpak) | Alt-Fire | Primary | 40% / 50% / 10% | 0% / 100% / 0% |

### Default Equal Thirds (33.3% / 33.3% / 33.3%) (182)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Acceltra](https://wfsim.app/weapons/Acceltra) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Acrid](https://wfsim.app/weapons/Acrid) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Aegrit](https://wfsim.app/weapons/Aegrit) | — | Secondary | 50% / 20% / 30% | 33.3% / 33.3% / 33.3% |
| [Aeolak](https://wfsim.app/weapons/Aeolak) | Base | Primary | 25% / 38.3% / 28.3% | 33.3% / 33.3% / 33.3% |
| [Afentis](https://wfsim.app/weapons/Afentis) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [Akbolto](https://wfsim.app/weapons/Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Akbolto Prime](https://wfsim.app/weapons/Akbolto_Prime) | — | Secondary | 10% / 86% / 4% | 33.3% / 33.3% / 33.3% |
| [Aksondol](https://wfsim.app/weapons/Aksondol) | — | Secondary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [Alternox](https://wfsim.app/weapons/Alternox) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Angstrum](https://wfsim.app/weapons/Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Atomos](https://wfsim.app/weapons/Atomos) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Ballistica](https://wfsim.app/weapons/Ballistica) | Charged | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Ballistica](https://wfsim.app/weapons/Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [Bolto](https://wfsim.app/weapons/Bolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Boltor](https://wfsim.app/weapons/Boltor) | Base | Primary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Boltor](https://wfsim.app/weapons/Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [Bubonico](https://wfsim.app/weapons/Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cantare](https://wfsim.app/weapons/Cantare) | — | Secondary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [Castanas](https://wfsim.app/weapons/Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Catchmoon](https://wfsim.app/weapons/catchmoon_primary) | — | Primary | 41.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Catchmoon](https://wfsim.app/weapons/catchmoon_secondary) | — | Secondary | 36.5% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cerata](https://wfsim.app/weapons/Cerata) | Throw | Melee | 16.4% / 19.4% / 25.9% | 33.3% / 33.3% / 33.3% |
| [Cernos](https://wfsim.app/weapons/Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Cernos Prime](https://wfsim.app/weapons/Cernos_Prime) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Cestra](https://wfsim.app/weapons/Cestra) | Base | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Cestra](https://wfsim.app/weapons/Cestra) | Incarnon | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Cinta](https://wfsim.app/weapons/Cinta) | — | Primary | 0% / 80% / 20% | 33.3% / 33.3% / 33.3% |
| [Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Coda Pathocyst](https://wfsim.app/weapons/Coda_Pathocyst) | Throw | Melee | 16.5% / 15.2% / 26.9% | 33.3% / 33.3% / 33.3% |
| [Coda Sporothrix](https://wfsim.app/weapons/Coda_Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [Coda Tysis](https://wfsim.app/weapons/Coda_Tysis) | — | Secondary | 23.7% / 42.1% / 34.2% | 33.3% / 33.3% / 33.3% |
| [Corinth Prime](https://wfsim.app/weapons/Corinth_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cortege](https://wfsim.app/weapons/Cortege) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cyanex](https://wfsim.app/weapons/Cyanex) | Alt-Fire | Secondary | 4% / 42% / 54% | 33.3% / 33.3% / 33.3% |
| [Cyanex](https://wfsim.app/weapons/Cyanex) | Base | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Daikyu](https://wfsim.app/weapons/Daikyu) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [Dera](https://wfsim.app/weapons/Dera) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [Dera Vandal](https://wfsim.app/weapons/Dera_Vandal) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [Despair](https://wfsim.app/weapons/Despair) | Base | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Despair](https://wfsim.app/weapons/Despair) | Incarnon | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Detron](https://wfsim.app/weapons/Detron) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Drakgoon](https://wfsim.app/weapons/Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [Dread](https://wfsim.app/weapons/Dread) | Base | Primary | 5% / 5% / 90% | 33.3% / 33.3% / 33.3% |
| [Dread](https://wfsim.app/weapons/Dread) | Incarnon | Primary | 25% / 0% / 25% | 33.3% / 33.3% / 33.3% |
| [Dual Cestra](https://wfsim.app/weapons/Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Evensong](https://wfsim.app/weapons/Evensong) | — | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [Exergis](https://wfsim.app/weapons/Exergis) | — | Primary | 3.7% / 22.2% / 48.1% | 33.3% / 33.3% / 33.3% |
| [Falcor](https://wfsim.app/weapons/Falcor) | Throw | Melee | 8% / 16% / 32% | 33.3% / 33.3% / 33.3% |
| [Ferrox](https://wfsim.app/weapons/Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Fusilai](https://wfsim.app/weapons/Fusilai) | Base | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [Fusilai](https://wfsim.app/weapons/Fusilai) | Semi-Auto | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [Gammacor](https://wfsim.app/weapons/Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Glaive](https://wfsim.app/weapons/Glaive) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [Glaive Prime](https://wfsim.app/weapons/Glaive_Prime) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [Gorgon](https://wfsim.app/weapons/Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [Gorgon Wraith](https://wfsim.app/weapons/Gorgon_Wraith) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [Grimoire](https://wfsim.app/weapons/Grimoire) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Halikar](https://wfsim.app/weapons/Halikar) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Halikar Wraith](https://wfsim.app/weapons/Halikar_Wraith) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Helstrum](https://wfsim.app/weapons/Helstrum) | — | Companion | 55% / 45% / 0% | 33.3% / 33.3% / 33.3% |
| [Higasa](https://wfsim.app/weapons/Higasa) | — | Primary | 0% / 60% / 40% | 33.3% / 33.3% / 33.3% |
| [Hikou](https://wfsim.app/weapons/Hikou) | — | Secondary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [Hikou Prime](https://wfsim.app/weapons/Hikou_Prime) | — | Secondary | 10% / 85% / 5% | 33.3% / 33.3% / 33.3% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Javlok](https://wfsim.app/weapons/Javlok) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [Javlok](https://wfsim.app/weapons/Javlok) | Base | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kestrel](https://wfsim.app/weapons/Kestrel) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [Kestrel Prime](https://wfsim.app/weapons/Kestrel_Prime) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [Kompressa](https://wfsim.app/weapons/Kompressa) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kulstar](https://wfsim.app/weapons/Kulstar) | — | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kunai](https://wfsim.app/weapons/Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Kunai](https://wfsim.app/weapons/Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga) | — | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kuva Drakgoon](https://wfsim.app/weapons/Kuva_Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [Kuva Seer](https://wfsim.app/weapons/Kuva_Seer) | — | Secondary | 20% / 52% / 28% | 33.3% / 33.3% / 33.3% |
| [Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Laetum](https://wfsim.app/weapons/Laetum) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Larkspur](https://wfsim.app/weapons/Larkspur) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Laser Rifle](https://wfsim.app/weapons/Laser_Rifle) | — | Companion | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Laser Rifle Prime](https://wfsim.app/weapons/Prime_Laser_Rifle) | — | Companion | 10% / 70% / 20% | 33.3% / 33.3% / 33.3% |
| [Lenz](https://wfsim.app/weapons/Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Lex](https://wfsim.app/weapons/Lex) | Incarnon | Secondary | 30% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Lex Prime](https://wfsim.app/weapons/Lex_Prime) | Incarnon | Secondary | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Miter](https://wfsim.app/weapons/Miter) | Incarnon | Primary | 20% / 10% / 70% | 33.3% / 33.3% / 33.3% |
| [MK1-Kunai](https://wfsim.app/weapons/MK1-Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1-Kunai](https://wfsim.app/weapons/MK1-Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [MK1-Paris](https://wfsim.app/weapons/MK1-Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1-Paris](https://wfsim.app/weapons/MK1-Paris) | Incarnon | Primary | 16.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [MK1-Strun](https://wfsim.app/weapons/MK1-Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Morgha](https://wfsim.app/weapons/Morgha) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Morgha](https://wfsim.app/weapons/Morgha) | Base | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Multron](https://wfsim.app/weapons/Multron) | — | Companion | 0% / 100% / 0% | 33.3% / 33.3% / 33.3% |
| [Mutalist Cernos](https://wfsim.app/weapons/Mutalist_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Mutalist Quanta](https://wfsim.app/weapons/Mutalist_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Mutalist Quanta](https://wfsim.app/weapons/Mutalist_Quanta) | Base | Primary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [Nataruk](https://wfsim.app/weapons/Nataruk) | — | Primary | 0% / 72% / 28% | 33.3% / 33.3% / 33.3% |
| [Nunchasa](https://wfsim.app/weapons/Nunchasa) | Alt-Fire | Primary | 0% / 25% / 25% | 33.3% / 33.3% / 33.3% |
| [Nunchasa](https://wfsim.app/weapons/Nunchasa) | Charged | Primary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [Orvius](https://wfsim.app/weapons/Orvius) | Throw | Melee | 20% / 5% / 75% | 33.3% / 33.3% / 33.3% |
| [Paracyst](https://wfsim.app/weapons/Paracyst) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Paris](https://wfsim.app/weapons/Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Paris](https://wfsim.app/weapons/Paris) | Incarnon | Primary | 20.6% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Paris Prime](https://wfsim.app/weapons/Paris_Prime) | Base | Primary | 2.5% / 80% / 17.5% | 33.3% / 33.3% / 33.3% |
| [Paris Prime](https://wfsim.app/weapons/Paris_Prime) | Incarnon | Primary | 19.2% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Pathocyst](https://wfsim.app/weapons/Pathocyst) | Throw | Melee | 17% / 14.9% / 27.1% | 33.3% / 33.3% / 33.3% |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Phenmor](https://wfsim.app/weapons/Phenmor) | Base | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Prisma Gorgon](https://wfsim.app/weapons/Prisma_Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [Prisma Lenz](https://wfsim.app/weapons/Prisma_Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Prisma Tetra](https://wfsim.app/weapons/Prisma_Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Proboscis Cernos](https://wfsim.app/weapons/Proboscis_Cernos) | — | Primary | 37% / 11% / 52% | 33.3% / 33.3% / 33.3% |
| [Quanta](https://wfsim.app/weapons/Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Quanta Vandal](https://wfsim.app/weapons/Quanta_Vandal) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Quellor](https://wfsim.app/weapons/Quellor) | Alt-Fire | Primary | 42.9% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Rakta Ballistica](https://wfsim.app/weapons/Rakta_Ballistica) | Charged | Secondary | 5% / 90% / 5% | 33.3% / 33.3% / 33.3% |
| [Rakta Ballistica](https://wfsim.app/weapons/Rakta_Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [Rakta Cernos](https://wfsim.app/weapons/Rakta_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Sancti Castanas](https://wfsim.app/weapons/Sancti_Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Scourge](https://wfsim.app/weapons/Scourge) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Scourge Prime](https://wfsim.app/weapons/Scourge_Prime) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Scyotid](https://wfsim.app/weapons/Scyotid) | Semi-Auto | Secondary | 0% / 20% / 0% | 33.3% / 33.3% / 33.3% |
| [Secura Dual Cestra](https://wfsim.app/weapons/Secura_Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Sepulcrum](https://wfsim.app/weapons/Sepulcrum) | Alt-Fire | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [Sepulcrum](https://wfsim.app/weapons/Sepulcrum) | Base | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [Simulor](https://wfsim.app/weapons/Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Spira Prime](https://wfsim.app/weapons/Spira_Prime) | — | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Sporelacer](https://wfsim.app/weapons/sporelacer_primary) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Sporelacer](https://wfsim.app/weapons/sporelacer_secondary) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Sporothrix](https://wfsim.app/weapons/Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [Stahlta](https://wfsim.app/weapons/Stahlta) | Base | Primary | 14% / 32% / 54% | 33.3% / 33.3% / 33.3% |
| [Stahlta](https://wfsim.app/weapons/Stahlta) | Charged | Primary | 20% / 30% / 50% | 33.3% / 33.3% / 33.3% |
| [Staticor](https://wfsim.app/weapons/Staticor) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Stinger](https://wfsim.app/weapons/Stinger) | — | Companion | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun](https://wfsim.app/weapons/Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun Prime](https://wfsim.app/weapons/Strun_Prime) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun Wraith](https://wfsim.app/weapons/Strun_Wraith) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Stug](https://wfsim.app/weapons/Stug) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Stug](https://wfsim.app/weapons/Stug) | Incarnon | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Supra](https://wfsim.app/weapons/Supra) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Supra Vandal](https://wfsim.app/weapons/Supra_Vandal) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Synoid Gammacor](https://wfsim.app/weapons/Synoid_Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Synoid Simulor](https://wfsim.app/weapons/Synoid_Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Talons](https://wfsim.app/weapons/Talons) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Telos Akbolto](https://wfsim.app/weapons/Telos_Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Telos Boltor](https://wfsim.app/weapons/Telos_Boltor) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Telos Boltor](https://wfsim.app/weapons/Telos_Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [Tenet Detron](https://wfsim.app/weapons/Tenet_Detron) | Alt-Fire | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Detron](https://wfsim.app/weapons/Tenet_Detron) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Diplos](https://wfsim.app/weapons/Tenet_Diplos) | Base | Secondary | 40% / 32% / 28% | 33.3% / 33.3% / 33.3% |
| [Tenet Envoy](https://wfsim.app/weapons/Tenet_Envoy) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Ferrox](https://wfsim.app/weapons/Tenet_Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Tenet Plinx](https://wfsim.app/weapons/Tenet_Plinx) | Alt-Fire | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Quanta](https://wfsim.app/weapons/Tenet_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Spirex](https://wfsim.app/weapons/Tenet_Spirex) | — | Secondary | 33.3% / 16.7% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Tetra](https://wfsim.app/weapons/Tenet_Tetra) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Tetra](https://wfsim.app/weapons/Tenet_Tetra) | Base | Primary | 22% / 56% / 22% | 33.3% / 33.3% / 33.3% |
| [Tetra](https://wfsim.app/weapons/Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Tysis](https://wfsim.app/weapons/Tysis) | — | Secondary | 18.4% / 46.9% / 34.7% | 33.3% / 33.3% / 33.3% |
| [Vectis](https://wfsim.app/weapons/Vectis) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Wolf Sledge](https://wfsim.app/weapons/Wolf_Sledge) | Throw | Melee | 51% / 3% / 46% | 33.3% / 33.3% / 33.3% |
| [Xoris](https://wfsim.app/weapons/Xoris) | Throw | Melee | 20% / 34% / 46% | 33.3% / 33.3% / 33.3% |
| [Zarr](https://wfsim.app/weapons/Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [Zarr](https://wfsim.app/weapons/Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |

