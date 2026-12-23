> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/ja/mechanics/magnetic-electricity | Simulator: https://wfsim.app/ja/mechanics/magnetic-electricity#magnetic-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/magnetic-electricity | Reuse: https://wfsim.app/ja/reuse

# 磁気・電気状態異常

- **対象属性**: **磁気**（冷気＋電気）· **電気**（単一属性）· **ガス**（同一の範囲統合プール仕様）
- **電気／ガスのティック**: **0 秒**即時 1 ティック目（`t = 0..5 s`、**計 6 ティック**）、統合表示かつ**独立 6 秒タイマー**（更新なし）
- **磁気の破壊前倍率**: 1 スタック **+100%**、以降 1 スタックごと `+25%`、10 スタックで最大 **+325%**（`4.25×`）（シールド＆オーバーガード限定）
- **磁気破壊の基礎値**: `Q = 最大値 × 0.5% × N` を `÷ (1 + max(W, 0) × V) × A` で正規化（**`W` が低いほど高ダメージ**）
- **状態異常ダメージ倍率**: 磁気破壊の強制電気 DoT では**二乗 `S²`**（第 1 段階と第 2 段階の両方で乗算）
- **ヘッドショット着弾基準 `L`**: 最新の電気／ガススタックがプール全体の **`L = 1 + ヘッドショット%`** とヘッドショットキル判定を決定


> [!TLDR] 要点まとめ — 磁気・電気のビルドを変える 5 つのルール
> * **磁気付与中のシールド／オーバーガード破壊で電気が発生する**：`N` スタックの磁気下で破壊すると、単発の電気破壊パケット *＋* ターゲットの共有電気プールへの通常電気 1 スタックが強制発生します。参照されるのは**破壊した武器の MOD のみ**（`+電気%`、状態異常ダメージ、勢力、状態異常時間；`+磁気%` は無関係）。
> * **固有弱点倍率 `W` が低い武器ほど磁気破壊ダメージが高い**：分母に `W` が入る（人型敵では `2 ÷ (1 + W)`）ため、`W = 0` の武器（**全近接**、**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**、**[Amprex](https://wfsim.app/weapons/Amprex)**）は `W = 1.0` の武器（**[Lanka](https://wfsim.app/weapons/Lanka)**、**[Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)**、**[Nataruk](https://wfsim.app/weapons/Nataruk)**）の**ちょうど 2 倍**の磁気破壊ダメージを出します。ヘッドショット MOD は `W` を一切変えません。
> * **`+状態異常ダメージ` は磁気破壊 DoT に二重適用（`S²`）される**：第 1 段階で `S` が 1 回、第 2 段階の強制電気で `S` がもう 1 回乗るため、**`+90%` 状態異常ダメージ（`S = 1.9`）で破壊 DoT ティックが `3.61×`** に跳ね上がります。
> * **最新の電気（またはガス）ヒットがプール全体のヘッドショット倍率 `L` を決定する**：古いヘッドショットの種（Seed）自体は消えませんが、胴体異常を 1 発混ぜた瞬間にプール全体の第 2 倍率が `L = 1.0` へ落ちてヘッドショットキル判定も失われます。逆に磁気破壊の*後*にヘッドショット電気を 1 発入れれば、巨大な破壊シードごと **`L = 1 + ヘッドショット%`** へ引き上げられます。
> * **電気は火炎のように持続時間を更新しない**：全スタックが 1 つのティック数値へ統合表示されますが、各スタックは独自の 6 秒タイマーで個別に期限切れになり、約 3 秒の本体スタンも効果中は更新できません。

## 主な計算式

| 仕様 | 計算式・定数 | 適用範囲と例外 |
| --- | --- | --- |
| **電気スタック種（Seed）** | `Seed_i = 0.5 × ModdedBase × Crit × HitPart_i × Faction × (1 + ElecMod) × S` | 発生ごとにスナップショット；6 秒間で 6 ティック（`t = 0..5 s`、半径 3 m） |
| **電気／ガス ティック** | `Tick(t) = (∑ Seed_i) × Faction × L_latest × Mitigation(t)` | `L_latest` は**最新**スタックの命中部位を使用（`1 + Headshot%` 対 `1.0`） |
| **磁気 破壊前増幅** | `+100%`（1 スタック）+ 追加ごとに `25%` → **10 スタックで `+325%`** | シールド＆オーバーガードにのみ乗算（ヘルス無効）；自然回復を停止 |
| **磁気破壊 第 1 段階** | `Q = MaxPool × 0.5% × N` · `Packet1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`；人型敵 `(V=1, A=2)` → 実質 **`2 ÷ (1 + W)`** |
| **磁気破壊 第 2 段階** | 強制 1 スタック電気（胴体ヒット、`L_latest = 1.0` 化）：`Tick = 0.5 × Packet1 × S × (1 + ElecMod) × F` | `+状態異常ダメージ` **`S²` 二重適用**；`+磁気%` は無視 |

---

## 1. 磁気と電気が 1 つのパイプラインを共有する理由

**電気**は単一属性、**磁気**（冷気＋電気）は複合属性ですが、ゲームエンジンの内部では密接に連結されています：

1. **磁気下でシールドまたはオーバーガードを破壊すると直接電気が生成される**：即時の純電気破壊パケット 1 回 **＋** 通常の電気状態異常 1 スタックが強制発生します。
2. **どちらも同一の統合電気プールに入る**：強制発生した破壊異常は共有プールのクロックと合算器に入り込み、同時にプール全体の部位基準 `L` を一時的に胴体（`1.0`）へリセットします。
3. **電気とガスは「第 2 ヘッドショット着弾層」を共有する**：ティックが物理的な部位に着弾する DoT 状態異常はこの 2 つだけなので、電気の最新スタック基準ルールを理解すればガスも同時に把握できます。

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

## 2. 電気状態異常（テスラ連鎖）

### 基本特性と第 3 の DoT モデル

Warframe の DoT 状態異常には **3 種類**のエンジンモデルが存在し、電気（およびガス）はモデル 3 に属します：

| エンジンモデル | 該当状態異常 | ティック表示 | 持続時間タイマー |
| --- | --- | --- | --- |
| **1 · 完全独立** | 切断、毒 | スタックごとに別表示 | スタックごとに独立 6 秒タイマー |
| **2 · 統合＋更新** | 火炎 | 1 秒ごとに統合 1 表示 | 新スタック追加で**全既存スタックのタイマーを更新** |
| **3 · 統合・更新なし** | **電気、ガス** | 1 秒ごとに統合 1 表示 | **独立 6 秒タイマー — 古いスタックは更新されない** |

電気の 5 つの固定パラメータ：
* **遅延 0 秒（即時 1 ティック目）**：`t = 0, 1, 2, 3, 4, 5 s` に発生（基礎 6 秒で**計 6 ティック**；状態異常時間を極端に下げても `t = 0` の 1 ティック目は必ず発生）。
* **スタック無制限**、ホスト周囲 **3 m** 固定のアーク範囲。
* **更新不可の約 3 秒スタン**：スタンするのは感染したホストのみ（3 m 以内の周囲の敵はダメージのみ）。スタン時間は状態異常時間を無視し、**効果中の再更新はできません**。

### 電気ダメージの厳密計算式

```text
Stack Seed S(i)   = Modded Base × Crit × Hit-Part × Faction × Status Damage S
Base Tick Damage  = 0.5 × (Σ S(i)) × (1 + Electricity Mod%) × Faction
Final Tick Damage = Base Tick Damage × Landing Multiplier L × Live Armor / Resistances / Viral
```

| 項 | 意味 |
| --- | --- |
| `Modded Base` | 基礎ダメージ × 基礎ダメージ MOD のみ（属性 MOD は含まない；ビーム武器は統合マルチショット `M` と現在ランプも乗算） |
| `Hit-Part` | 胴体 `1.0` · 標準頭部 `3 × (1 + Headshot%)`（ヘッドショットクリティカル時はクリティカル倍率 2 倍：`1 + k × (2×CD - 1)`） |
| `Faction` | **2 回（`F²`）** 乗算 — `S(i)` 内で 1 回、統合ティック側で 1 回 |
| `L` | プールが頭部基準のとき `1 + Headshot%` · 胴体基準のとき `1.0` |

### 第 2 ヘッドショット着弾層 `L` と最新スタック基準

毒・火炎・切断・爆発のティックは身体部位に着弾しないため、ヘッドショット倍率が入るのは最初の種（Seed）内の 1 回だけです。**ティックが部位に着弾するのは電気とガスだけ**であり、頭部基準のときは*統合プール全体*へ 2 回目の **`L = 1 + Headshot%`** が掛かります（デッドヘッド系アルケイン、インカーノンのヘッドショット進化が対象；Acuity 系弱点 MOD は除外）。

* **例（`+80%` ヘッドショットダメージ）**：標準頭部ヒット = `3 × 1.8 = 5.4×`。毒や火炎のヘッドショットは **`5.4×`** のままですが、電気とガスのヘッドショットは `5.4 × 1.8 =` **`9.72×`** に到達します。
* **最新スタック基準ルール**：
  1. **古い種は縮小しない**：先に入ったヘッドショットやヘッドショットクリティカルの種はスナップショット値をそのまま維持します。
  2. **最も新しく付与されたスタックがプール全体の `L` とヘッドショットキル判定を決める**：頭部 10 回→胴体 1 回で瞬時にプール全体が `L = 1.0`（ヘッドショットキル扱い不可）へ低下し、胴体 10 回→頭部 1 回なら全 11 スタックが `L = 1 + Headshot%` へ引き上げられます（致死ティックもヘッドショットキル認定）。
* **半径 3 m の周囲アーク**：周囲の敵はホストの統合シード全量（頭部由来の高ダメージ含む）を状態異常アイコンなしで受けます。周囲の敵にも `L` が乗るかはホスト最新スタック部位から隣接敵の最近接部位への 3D 幾何判定次第（頭部基準の集団姿勢で約 **5%**；平地での胴体基準や磁気破壊アークでは **0%**／`L = 1.0`）。ホスト撃破と同時に電気アークは即消滅します。

> [!BUILD]
> ヘッドショット主体の電気／ガス武器（デッドヘッド装備の **[Laetum](https://wfsim.app/weapons/Laetum)** など）では、最後の 1 スタックを必ず頭へ当ててください。同じ命中内訳（頭 `2`＋胴 `1`）でも、最後が頭か胴かだけで火力が丸ごと **`1.8×`** 変わります。

#### 計算例：頭／胴の付与順で電気ティックが 1.8 倍変化する

**条件**：**[Laetum](https://wfsim.app/weapons/Laetum)** 通常形態（MOD 後基礎 `160`、基礎クリ倍率 `2.2×`）、ヘッドショット `+80%`（`P = 5.4`、`L = 1.8`）、電気 `+200%`（`×3`）、装甲なし。
1 スタック種（`× 0.5`）：胴非クリ **`80`** · 頭非クリ **`432`** · 頭黄クリ **`1,900.8`**。

| 付与順 | 統合計算式 | 表示ティック | ヘッドショットキル扱い |
| --- | --- | :---: | :---: |
| **頭 → 頭 → 胴**（非クリ） | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **不可**（最後が胴） |
| **胴 → 頭 → 頭**（非クリ） | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **可**（最後が頭） |
| **頭（クリ）→ 頭 → 胴** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **不可**（クリ種は残るが `1.8×` 喪失） |
| **胴 → 胴 → 頭（クリ）** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **可**（プール全体に `1.8×`） |

ガスでもまったく同じ計算になります。


---

## 3. ガスと電気の比較

ガス（火炎＋毒）は電気と **0 秒即時 1 ティック目**、**統合表示・独立 6 秒タイマー**、**最新スタック `L` 基準**、**武器キル帰属**を共有しつつ、次の 4 点が異なります：

| 項目 | 電気 | ガス |
| --- | --- | --- |
| **属性 MOD スケーリング** | **あり** — `(1 + 電気%)` | **なし** — 火炎・毒 MOD を無視 |
| **スタック上限と範囲** | **無制限** · 固定 **3 m** | **10 スタック** · **3 m**＋`0.3 m`/スタック（最大 **6 m**） |
| **ホスト撃破後** | アークは即消滅 | **ガス雲がその場に残り最後までティック継続** |
| **CC（行動阻害）** | 約 3 秒ホストスタン（更新不可） | なし |

---

## 4. 磁気状態異常と二段階破壊ダメージ

磁気は**破壊前増幅**と**二段階破壊バースト**の 2 フェーズで処理されます。


### フェーズ 1：破壊前（磁気スタック増幅）
* **持続と上限**：1 スタック **6 秒**、最大 **10 スタック**（全発生源共通で FIFO 置換）。
* **シールド＆オーバーガード倍率**：1 スタック **+100%**（`2.00×`）、追加 1 スタックごとに **+25%**、**10 スタックで最大 +325%（`4.25×`）**。シールド自然回復も停止。シールドとオーバーガード専用でヘルスには無効。

### フェーズ 2：破壊の瞬間（4 ステップ計算式）

`N` スタック（`1 ≤ N ≤ 10`）の磁気が付いた状態でシールドまたはオーバーガードが破壊された瞬間、エンジンは **`N` をスナップショット**し、**すべての補正（`W`、`+電気%`、状態異常ダメージ、状態異常時間、勢力）を破壊した武器から参照**します（別武器のプライマーで 10 スタック付与していても関係ありません）：

```text
Step 1 · Raw Source:        Q = Max Shield or Overguard × 0.5% × N
Step 2 · Weakness Norm:     Norm = Q ÷ (1 + max(W, 0) × V)
                            Break Base Seed = Norm × S (1st) × Target Factor A × Final Buff
Step 3 · Stage 1 Packet:    Packet1 = Break Base Seed × Faction × Armor / Resistances
Step 4 · Stage 2 Elec Proc: Forced Seed = Break Base Seed × S (2nd → S²) × Faction
```

* **第 1 段階（単発破壊パケット）**：胴体固定、クリティカル不可、ヘッドショット倍率と `+磁気%` を無視、敵が電気*異常*無効でもダメージは発生。さらにオーバーガード破壊パケットが下のシールドを割った場合は、**2 回目の磁気破壊が連鎖**します。
* **第 2 段階（強制電気異常 — `S²` 二重適用）**：共有電気プールへ通常電気 1 スタックを強制投入（`0 s` 初段、`6 s`、`3 m` アーク）。Step 2 と Step 4 の両方で `S` が掛かるため、**状態異常ダメージは DoT を二乗（`S²`）で伸ばします** — `+90%` 状態異常ダメージ（`S = 1.9`）で破壊 DoT ティックは **`3.61×`**。破壊武器の **`+電気%`**、状態異常時間、勢力（`F²`）を参照し、`+磁気%` は無視します。

### 全 5 段階の固有弱点倍率（`W`）武器ティア

**`W`** は各武器の基礎プロファイルに埋め込まれた隠れ固有値です（インカーノン形態やセカンダリ射撃も継承；**ヘッドショット MOD、デッドヘッド、進化の影響は一切受けません**）。分母 `1 + max(W, 0) × V` に入るため、**`W` が低い武器ほど磁気破壊ダメージが高く**なります：

```text
Magnetic Break Humanoid Multiplier  2 / (1 + W)   (lower W = higher break damage)
  W = 0.0  [####################]  2.00x Q  (10.0% pool @ 10 stacks) — All Melee, Kuva Nukor, Amprex
  W = 0.2  [################    ]  1.67x Q  ( 8.3% pool @ 10 stacks) — Torid, Phantasma, Tenet Cycron
  W = 0.4  [##############      ]  1.43x Q  ( 7.1% pool @ 10 stacks) — Vectis / Vulkar / Snipetron
  W = 0.5  [#############       ]  1.33x Q  ( 6.7% pool @ 10 stacks) — Laetum, Burston, Phenmor
  W = 1.0  [##########          ]  1.00x Q  ( 5.0% pool @ 10 stacks) — Lanka, Rubico, Nataruk, Akarius
```

| 固有 `W` | 人型倍率 `2÷(1+W)` | 10 スタック時最大値比 | カテゴリ傾向と代表武器 |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **全近接**（**[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)**、**[Xoris](https://wfsim.app/weapons/Xoris)**、**[Harmony](https://wfsim.app/weapons/Harmony)**、**[Hate](https://wfsim.app/weapons/Hate)**、**[Okina Prime](https://wfsim.app/weapons/Okina_Prime)**）、多くのアークガン（**[Grattler](https://wfsim.app/weapons/Grattler)**、**[Imperator Vandal](https://wfsim.app/weapons/Imperator_Vandal)**、**[Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga)**、**[Corvas Prime](https://wfsim.app/weapons/Corvas_Prime)**）、非弱点ビーム／ランチャー（**[Amprex](https://wfsim.app/weapons/Amprex)**、**[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**、**[Tenet Arca Plasmor](https://wfsim.app/weapons/Tenet_Arca_Plasmor)**、**[Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris)**、**[Kuva Tonkor](https://wfsim.app/weapons/Kuva_Tonkor)**、**[Tenet Envoy](https://wfsim.app/weapons/Tenet_Envoy)**、**[Stahlta](https://wfsim.app/weapons/Stahlta)**、**[Scourge Prime](https://wfsim.app/weapons/Scourge_Prime)**、**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**、**[Atomos](https://wfsim.app/weapons/Atomos)**、**[Gammacor](https://wfsim.app/weapons/Gammacor)**、**[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**、**[Spectra Vandal](https://wfsim.app/weapons/Spectra_Vandal)**、**[Coda Pox](https://wfsim.app/weapons/Coda_Pox)**、**[Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum)**） |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | 自動ライフル、ショットガン、フルオートピストル、センチネル武器（**[Torid](https://wfsim.app/weapons/Torid)**、**[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**、**[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[Boar Prime](https://wfsim.app/weapons/Boar_Prime)**、**[Strun Prime](https://wfsim.app/weapons/Strun_Prime)**、**[Felarx](https://wfsim.app/weapons/Felarx)**、**[Cedo Prime](https://wfsim.app/weapons/Cedo_Prime)**、**[Kuva Sobek](https://wfsim.app/weapons/Kuva_Sobek)**、**[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**、**[Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr)**、**[Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr)**、**[Braton Prime](https://wfsim.app/weapons/Braton_Prime)**、**[Boltor Prime](https://wfsim.app/weapons/Boltor_Prime)**、**[Soma Prime](https://wfsim.app/weapons/Soma_Prime)**、**[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**、**[Ocucor](https://wfsim.app/weapons/Ocucor)**、**[Furis](https://wfsim.app/weapons/Furis)**、**[Dual Toxocyst](https://wfsim.app/weapons/Dual_Toxocyst)**、**[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)**、**[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**、**[Helstrum](https://wfsim.app/weapons/Helstrum)**） |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **古典スナイパー 6 種のみ**：**[Vectis](https://wfsim.app/weapons/Vectis) / [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime)**、**[Vulkar](https://wfsim.app/weapons/Vulkar) / [Vulkar Wraith](https://wfsim.app/weapons/Vulkar_Wraith)**、**[Snipetron](https://wfsim.app/weapons/Snipetron) / [Snipetron Vandal](https://wfsim.app/weapons/Snipetron_Vandal)** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | セミ／バーストライフル、精密ピストル、投擲ナイフ（**[Phenmor](https://wfsim.app/weapons/Phenmor)**、**[Burston Prime](https://wfsim.app/weapons/Burston_Prime)**、**[Latron Prime](https://wfsim.app/weapons/Latron_Prime)**、**[Sybaris Prime](https://wfsim.app/weapons/Sybaris_Prime)**、**[Tiberon Prime](https://wfsim.app/weapons/Tiberon_Prime)**、**[Lenz](https://wfsim.app/weapons/Lenz)**、**[Ferrox](https://wfsim.app/weapons/Ferrox)**、**[Laetum](https://wfsim.app/weapons/Laetum)**、**[Lex Prime](https://wfsim.app/weapons/Lex_Prime)**、**[Sicarus Prime](https://wfsim.app/weapons/Sicarus_Prime)**、**[Knell Prime](https://wfsim.app/weapons/Knell_Prime)**、**[Tenet Plinx](https://wfsim.app/weapons/Tenet_Plinx)**、**[Coda Catabolyst](https://wfsim.app/weapons/Coda_Catabolyst)**、**[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)**、**[Grimoire](https://wfsim.app/weapons/Grimoire)**、**[Marelok](https://wfsim.app/weapons/Marelok)**、**[Mausolon](https://wfsim.app/weapons/Mausolon)**、**[Cyngas](https://wfsim.app/weapons/Cyngas)**） |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | 弓、高倍率スナイパー／レールガンおよび一部爆発武器（**[Lanka](https://wfsim.app/weapons/Lanka)**、**[Rubico](https://wfsim.app/weapons/Rubico) / [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)**、**[Perigale Prime](https://wfsim.app/weapons/Perigale_Prime)**、**[Opticor Vandal](https://wfsim.app/weapons/Opticor_Vandal)**、**[Nataruk](https://wfsim.app/weapons/Nataruk)**、**[Dread](https://wfsim.app/weapons/Dread)**、**[Paris Prime](https://wfsim.app/weapons/Paris_Prime)**、**[Cernos Prime](https://wfsim.app/weapons/Cernos_Prime)**、**[Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime)**、**[Cinta](https://wfsim.app/weapons/Cinta)**、**[Miter](https://wfsim.app/weapons/Miter)**、**[Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime)**、**[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)**） |

**ターゲット側の弱点係数 `(V, A)`**：
* **標準人型敵**（ヘビーガンナー、クルーマン、スラックス、レガサイト）：`V = 1.0, A = 2.0` → `W = 0.0` と `W = 1.0` でまるまる `2×` の差。
* **デモリッシャー・デバウアー**：`V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)`（全 5 ティアとも `2.00 × Q` の 5% 以内に収束）。
* **テックロット・ババウ＆アコライト**：正規化をスキップ → `W` に関係なく一律 **`1.00 × Q`**。

### ヘッドショット電気プールとの相互作用

第 2 段階の強制電気は**胴体ヒット**として共有プールへ入るため：
1. 破壊の瞬間に既存の頭部基準電気プールが一時的に `L = 1.0` へ引き下げられます（既存の頭部種自体は保持）。
2. **破壊後に通常のヘッドショット電気を 1 発当てる**とプール全体が `L = 1 + Headshot%` へ反転し、**巨大なシールド／オーバーガード由来の磁気破壊シードまでヘッドショット倍率で増幅**されます。

> [!BUILD]
> 鋼の道のりのエクシマス・オーバーガードに対して磁気破壊を最大化するなら、**`+状態異常ダメージ`（`S²`）**と **`+電気%`** を積んだ **`W = 0.0` または `W = 0.2`** の武器で割り（破壊目的で `+磁気%` を盛らない）、デッドヘッド運用時は破壊直後にヘッドショット電気を 1 発差し込みましょう。

---

## 5. 段階別計算例

#### オーバーガード破壊の段階計算：Laetum（W=0.5）素状態から S²・勢力・破壊後ヘッド引き上げまで

**ターゲット**：Lv50 鋼の道のりコラプト・ヘビーガンナー・エクシマス（装甲剥がし済み、最大オーバーガード **`103,623`**、`V=1, A=2`）、**磁気 10 スタック**。
**破壊武器**：**[Laetum](https://wfsim.app/weapons/Laetum)**（`W = 0.5`、ヘッドショット `+80%`、磁気 `+200%`）。

1. **原資**：`Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **弱点正規化**：`5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **補正ごとの推移**：
   * **素状態**（電気なし、S なし、勢力なし）：第 1 段階 **`6,908`** · 第 2 段階ティック **`3,454`**（6 ティック計 `20,724`；`+200%` 磁気と `+80%` ヘッドショットはここへ一切寄与しない）。
   * **`+165%` 電気を追加**：第 1 段階は変わらず **`6,908`** · 第 2 段階ティック `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**。
   * **`+90%` 状態異常ダメージ（`S = 1.9`）を追加**：第 1 段階 **`13,126`**（`1× S`）· 第 2 段階ティック **`33,044`**（`9,153` に対して `1.9² = 3.61×`）。
   * **`+55%` 勢力（`F = 1.55`）を追加**：第 1 段階 **`20,345`** · 第 2 段階ティック **`79,387`**（`F²`）。
   * **装甲値 `900` あり**（軽減 `51.96%`、`× 0.4804`）：第 1 段階 **`9,774`** · 第 2 段階ティック **`38,138`**。
   * **装甲剥がし＋破壊後にヘッドショット電気 1 発（`L = 1.8`）**：破壊シード単体で **`142,897`/ティック**へ到達。


#### 全 5 段階 W ティアの比較：同一 Lv100 鋼の道のりクルーマン（最大シールド 19,157 · 10 スタック · Q = 957.85）

| 破壊武器ティア | 正規化 `Q÷(1+W)` | 素の第 1 段階 | 素の電気ティック | `+165% 電気 +90% S`：第 1 段階 | `+165% 電気 +90% S`：ティック（`S²`） | `W=1.0` 比 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**：**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)** / **[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**：**[Torid](https://wfsim.app/weapons/Torid)** / **[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**：**[Vectis Prime](https://wfsim.app/weapons/Vectis_Prime)** / **[Vulkar Wraith](https://wfsim.app/weapons/Vulkar_Wraith)** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**：**[Laetum](https://wfsim.app/weapons/Laetum)** / **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**：**[Lanka](https://wfsim.app/weapons/Lanka)** / **[Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)** / **[Nataruk](https://wfsim.app/weapons/Nataruk)** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

レベル別・1 スタック検算：**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**（`W = 0`、10 スタック）は Lv80（シールド `16,128`）で `806`、Shield Disruption `-18%`（`13,225`）で `661`、Lv100（`19,157`）で `958`、Lv120（`21,948`）で `1,097`。1 スタックのシールド `14,789` クルーマン（`Q = 73.95`）では **[Gammacor](https://wfsim.app/weapons/Gammacor)**（`W = 0`）が **`74`** に対し **[Lanka](https://wfsim.app/weapons/Lanka)**（`W = 1.0`）は **`37`**（シールド `18,486` のエリートクルーマンでは `92` 対 `46`）。


#### ターゲット種別比較（人型 vs デモリッシャー・デバウアー vs ババウ／アコライト · 100k プール · 装甲 900）

**条件**：シールド／オーバーガード `100,000`、磁気 10 スタック（`Q = 5,000`）、`+165%` 電気、`+90%` 状態異常ダメージ（`S = 1.9`）、`+55%` 勢力（`1.55`）、`+80%` ヘッドショット（`L = 1.8`）、装甲値 `900`（`× 0.4804`）。

| ターゲット種別 `(V, A)` | 武器 `W` | 正規化後 | 第 1 段階（装甲後） | 第 2 段階 胴体ティック | 破壊後ヘッド引き上げ（`L=1.8`） |
| --- | :---: | :---: | :---: | :---: | :---: |
| **標準人型**（`V=1.0, A=2.0`） | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| 同上 | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| 同上 | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **デモリッシャー・デバウアー**（`V=0.05, A=2.0`） | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **テックロット・ババウ／アコライト**（`1.0 × Q`） | 任意 `W` | 5,000 *(`×1`)* | **7,074** | **27,603** | **49,686** |


---

## 6. クイック比較表

| 項目 | 磁気（増幅＋破壊） | 電気（テスラ連鎖） | ガス（ガス雲） |
| --- | --- | --- | --- |
| **属性構成** | 冷気＋電気 | 単一（電気） | 火炎＋毒 |
| **初回ティックと持続** | 即時パケット＋`0 s` 強制電気（`6 s`） | **`0 s`**（`0..5 s`、6 ティック） | **`0 s`**（`0..5 s`、6 ティック） |
| **スタック上限** | `10` スタック（FIFO） | **無制限** | **`10` スタック** |
| **タイマー仕様** | 破壊時に `N` を確定し電気プールへ合流 | 統合表示・独立タイマー（更新なし） | 統合表示・独立タイマー（更新なし） |
| **属性 MOD 適用** | 磁気% 無視；**破壊武器の電気% を使用** | **あり** `(1 + 電気%)` | **なし**（火炎・毒とも無視） |
| **状態異常ダメージ** | パケット `1×`、強制電気 **`S²` 二重適用** | `1×`（`S`） | `1×`（`S`） |
| **固有弱点倍率 `W`** | **逆比例**：人型敵で `2÷(1+W)` | なし | なし |
| **第 2 着弾層 `L`** | 胴体として投入；最新電気スタックに従う | **あり**（最新スタックが全体を決定） | **あり**（最新スタックが全体を決定） |
| **範囲と撃破後** | 3 m アーク継承；撃破で消滅 | 固定 **3 m**；ホスト撃破で消滅 | **3 m → 6 m**；**ホスト撃破後も持続** |
| **CC／補助効果** | シールド／OG `+100%–+325%`、回復停止 | 約 3 秒ホストスタン（**更新不可**） | なし |

---

## 7. よくある誤解と真実

> [!MYTH]
> **Myth**: 磁気破壊ダメージは常に最大シールド／オーバーガードの 3%/スタックであり、どの武器で割っても同じになる。
> **Reality**: 基礎係数は **0.5%/スタック**で、それを `1 + max(W, 0) × V` で割りターゲット係数 `A` を掛けます。人型敵（`2 ÷ (1 + W)`）では、**`W = 0` の武器（全近接、[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor) 等）が `W = 1.0` の武器（[Lanka](https://wfsim.app/weapons/Lanka)、[Rubico Prime](https://wfsim.app/weapons/Rubico_Prime) 等）のちょうど 2 倍**の破壊ダメージを与えます。

> [!MYTH]
> **Myth**: デッドヘッドやヘッドショット MOD を装備すると `W` が上がって磁気破壊ダメージが下がる。
> **Reality**: `W` は武器に固定された固有値であり、MOD・アルケイン・進化では一切変化しません。ヘッドショットダメージで磁気破壊が弱まることはなく、破壊後にヘッドショット電気を 1 発当てればむしろ `L` で増幅できます。

> [!MYTH]
> **Myth**: 磁気破壊は磁気を付与したプライマー武器の MOD を参照し、`+磁気%` で伸びる。
> **Reality**: 参照されるステータスはすべて**シールドまたはオーバーガードを割った武器**のものです。第 2 段階は `+磁気%` を無視し、破壊武器の **`+電気%`**、状態異常時間、勢力、状態異常ダメージで伸びます。

> [!MYTH]
> **Myth**: 磁気破壊の電気異常に状態異常ダメージが乗るのは 1 回だけ。
> **Reality**: 第 1 段階で `S` が 1 回、第 2 段階の強制電気異常でもう 1 回 `S` が乗るため、**`S²` の二乗スケーリング**になります（`+90%` 状態異常ダメージ = ティック `3.61×`）。

> [!MYTH]
> **Myth**: 電気状態異常は火炎のように持続時間やスタンを無限に更新できる。
> **Reality**: 電気は表示上 1 つの数値へ統合されますが、**各スタックは独自の 6 秒タイマーで個別に終了**し、約 3 秒のスタンも**効果中は更新できません**。

> [!MYTH]
> **Myth**: ヘッドショットの後に胴体へ当てても、先に入れたヘッドショット電気／ガスには影響しない。
> **Reality**: 先に入ったヘッドショットの種は残りますが、**最新スタックの命中部位がプール全体の着弾倍率 `L` とヘッドショットキル判定を即座に上書き**します（`頭 → 頭 → 胴` と `胴 → 頭 → 頭` では `1 + ヘッドショット%` 倍の差が生じます）。

## Appendix: Complete Weapon Native Weakpoint (W) Index

### W = 0.0 (Humanoid net 2.00× · 87 non-melee + all 229 melee)

[Adarza Claws](https://wfsim.app/weapons/Adarza_Claws), [Aegrit](https://wfsim.app/weapons/Aegrit), [Afentis](https://wfsim.app/weapons/Afentis), [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime), [Amprex](https://wfsim.app/weapons/Amprex), [Angstrum](https://wfsim.app/weapons/Angstrum), [Arca Plasmor](https://wfsim.app/weapons/Arca_Plasmor), [Artemis Bow](https://wfsim.app/weapons/Artemis_Bow), [Atomos](https://wfsim.app/weapons/Atomos), [Balefire Charger](https://wfsim.app/weapons/Balefire_Charger), [Cantare](https://wfsim.app/weapons/Cantare), [Carmine Penta](https://wfsim.app/weapons/Carmine_Penta), [Castanas](https://wfsim.app/weapons/Castanas), [Chesa Claws](https://wfsim.app/weapons/Chesa_Claws), [Coda Pox](https://wfsim.app/weapons/Coda_Pox), [Corecracker](https://wfsim.app/weapons/Corecracker), [Crescent Claws](https://wfsim.app/weapons/Crescent_Claws), [Deconstructor](https://wfsim.app/weapons/Deconstructor), [Deconstructor Prime](https://wfsim.app/weapons/Deconstructor_Prime), [Desert Wind](https://wfsim.app/weapons/Desert_Wind), [Dex Pixia](https://wfsim.app/weapons/Dex_Pixia), [Diwata](https://wfsim.app/weapons/Diwata), [Embolist](https://wfsim.app/weapons/Embolist), [Exalted Blade](https://wfsim.app/weapons/Exalted_Blade), [Exergis](https://wfsim.app/weapons/Exergis), [Gammacor](https://wfsim.app/weapons/Gammacor), [Garuda Prime Talons](https://wfsim.app/weapons/Garuda_Prime_Talons), [Garuda Talons](https://wfsim.app/weapons/Garuda_Talons), [Glory](https://wfsim.app/weapons/Glory), [Helminth Claws](https://wfsim.app/weapons/Helminth_Claws), [Huras Claws](https://wfsim.app/weapons/Huras_Claws), [Ignis](https://wfsim.app/weapons/Ignis), [Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith), [Iron Staff](https://wfsim.app/weapons/Iron_Staff), [Javlok](https://wfsim.app/weapons/Javlok), [Kompressa](https://wfsim.app/weapons/Kompressa), [Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime), [Kulstar](https://wfsim.app/weapons/Kulstar), [Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor), [Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris), [Kuva Seer](https://wfsim.app/weapons/Kuva_Seer), [Kuva Tonkor](https://wfsim.app/weapons/Kuva_Tonkor), [Landslide Fists](https://wfsim.app/weapons/Landslide_Fists), [Lizzie](https://wfsim.app/weapons/Lizzie), [Medjay Claws](https://wfsim.app/weapons/Medjay_Claws), [Noctua](https://wfsim.app/weapons/Noctua), [Nukor](https://wfsim.app/weapons/Nukor), [Ogris](https://wfsim.app/weapons/Ogris), [Panzer Claws](https://wfsim.app/weapons/Panzer_Claws), [Penta](https://wfsim.app/weapons/Penta), [Pharaoh Claws](https://wfsim.app/weapons/Pharaoh_Claws), [Pox](https://wfsim.app/weapons/Pox), [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum), [Purgator 1](https://wfsim.app/weapons/Purgator_1), [Raksa Claws](https://wfsim.app/weapons/Raksa_Claws), [Regulators](https://wfsim.app/weapons/Regulators), [Sahasa Claws](https://wfsim.app/weapons/Sahasa_Claws), [Sancti Castanas](https://wfsim.app/weapons/Sancti_Castanas), [Scourge](https://wfsim.app/weapons/Scourge), [Scourge Prime](https://wfsim.app/weapons/Scourge_Prime), [Scyotid](https://wfsim.app/weapons/Scyotid), [Secura Penta](https://wfsim.app/weapons/Secura_Penta), [Seer](https://wfsim.app/weapons/Seer), [Shadow Claws](https://wfsim.app/weapons/Shadow_Claws), [Shadow Clones](https://wfsim.app/weapons/Shadow_Clones), [Shattered Lash](https://wfsim.app/weapons/Shattered_Lash), [Simulor](https://wfsim.app/weapons/Simulor), [Sly Claws](https://wfsim.app/weapons/Sly_Claws), [Smeeta Claws](https://wfsim.app/weapons/Smeeta_Claws), [Spectra](https://wfsim.app/weapons/Spectra), [Spectra Vandal](https://wfsim.app/weapons/Spectra_Vandal), [Stahlta](https://wfsim.app/weapons/Stahlta), [Staticor](https://wfsim.app/weapons/Staticor), [Stug](https://wfsim.app/weapons/Stug), [Sunika Claws](https://wfsim.app/weapons/Sunika_Claws), [Synoid Gammacor](https://wfsim.app/weapons/Synoid_Gammacor), [Synoid Simulor](https://wfsim.app/weapons/Synoid_Simulor), [Talons](https://wfsim.app/weapons/Talons), [Tenet Arca Plasmor](https://wfsim.app/weapons/Tenet_Arca_Plasmor), [Tenet Envoy](https://wfsim.app/weapons/Tenet_Envoy), [Tonkor](https://wfsim.app/weapons/Tonkor), [Valkyr Talons](https://wfsim.app/weapons/Valkyr_Talons), [Vasca Claws](https://wfsim.app/weapons/Vasca_Claws), [Venari Claws](https://wfsim.app/weapons/Venari_Claws), [Venari Prime Claws](https://wfsim.app/weapons/Venari_Prime_Claws), [Vizier Claws](https://wfsim.app/weapons/Vizier_Claws), [Whipclaw](https://wfsim.app/weapons/Whipclaw)

### W = 0.2 (Humanoid net 1.67× · 214 non-melee)

[Aeolak](https://wfsim.app/weapons/Aeolak), [Afuris](https://wfsim.app/weapons/Afuris), [Afuris Prime](https://wfsim.app/weapons/Afuris_Prime), [Akbronco](https://wfsim.app/weapons/Akbronco), [Akbronco Prime](https://wfsim.app/weapons/Akbronco_Prime), [Akjagara](https://wfsim.app/weapons/Akjagara), [Akjagara Prime](https://wfsim.app/weapons/Akjagara_Prime), [Aksomati](https://wfsim.app/weapons/Aksomati), [Aksomati Prime](https://wfsim.app/weapons/Aksomati_Prime), [Akstiletto](https://wfsim.app/weapons/Akstiletto), [Akstiletto Prime](https://wfsim.app/weapons/Akstiletto_Prime), [Akzani](https://wfsim.app/weapons/Akzani), [Alternox](https://wfsim.app/weapons/Alternox), [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime), [Arbucep](https://wfsim.app/weapons/Arbucep), [Argonak](https://wfsim.app/weapons/Argonak), [Artax](https://wfsim.app/weapons/Artax), [Astilla](https://wfsim.app/weapons/Astilla), [Astilla Prime](https://wfsim.app/weapons/Astilla_Prime), [AX-52](https://wfsim.app/weapons/AX-52), [Azima](https://wfsim.app/weapons/Azima), [Basmu](https://wfsim.app/weapons/Basmu), [Battacor](https://wfsim.app/weapons/Battacor), [Baza](https://wfsim.app/weapons/Baza), [Baza Prime](https://wfsim.app/weapons/Baza_Prime), [Boar](https://wfsim.app/weapons/Boar), [Boar Prime](https://wfsim.app/weapons/Boar_Prime), [Boltor](https://wfsim.app/weapons/Boltor), [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime), [Brakk](https://wfsim.app/weapons/Brakk), [Braton](https://wfsim.app/weapons/Braton), [Braton Prime](https://wfsim.app/weapons/Braton_Prime), [Braton Vandal](https://wfsim.app/weapons/Braton_Vandal), [Bronco](https://wfsim.app/weapons/Bronco), [Bronco Prime](https://wfsim.app/weapons/Bronco_Prime), [Bubonico](https://wfsim.app/weapons/Bubonico), [Burst Laser](https://wfsim.app/weapons/Burst_Laser), [Burst Laser Prime](https://wfsim.app/weapons/Burst_Laser_Prime), [Buzlok](https://wfsim.app/weapons/Buzlok), [Cedo](https://wfsim.app/weapons/Cedo), [Cedo Prime](https://wfsim.app/weapons/Cedo_Prime), [Cestra](https://wfsim.app/weapons/Cestra), [Coda Bassocyst](https://wfsim.app/weapons/Coda_Bassocyst), [Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico), [Coda Hema](https://wfsim.app/weapons/Coda_Hema), [Coda Sporothrix](https://wfsim.app/weapons/Coda_Sporothrix), [Coda Synapse](https://wfsim.app/weapons/Coda_Synapse), [Convectrix](https://wfsim.app/weapons/Convectrix), [Corinth](https://wfsim.app/weapons/Corinth), [Corinth Prime](https://wfsim.app/weapons/Corinth_Prime), [Cortege](https://wfsim.app/weapons/Cortege), [Corvas](https://wfsim.app/weapons/Corvas), [Corvas Prime](https://wfsim.app/weapons/Corvas_Prime), [Cryotra](https://wfsim.app/weapons/Cryotra), [Cyanex](https://wfsim.app/weapons/Cyanex), [Cycron](https://wfsim.app/weapons/Cycron), [Dera](https://wfsim.app/weapons/Dera), [Dera Vandal](https://wfsim.app/weapons/Dera_Vandal), [Deth Machine Rifle](https://wfsim.app/weapons/Deth_Machine_Rifle), [Deth Machine Rifle Prime](https://wfsim.app/weapons/Deth_Machine_Rifle_Prime), [Detron](https://wfsim.app/weapons/Detron), [Dex Furis](https://wfsim.app/weapons/Dex_Furis), [Drakgoon](https://wfsim.app/weapons/Drakgoon), [Dual Cestra](https://wfsim.app/weapons/Dual_Cestra), [Dual Coda Torxica](https://wfsim.app/weapons/Dual_Coda_Torxica), [Dual Decurion](https://wfsim.app/weapons/Dual_Decurion), [Dual Toxocyst](https://wfsim.app/weapons/Dual_Toxocyst), [EFV-5 Jupiter](https://wfsim.app/weapons/EFV-5_Jupiter), [Enkaus](https://wfsim.app/weapons/Enkaus), [Epitaph](https://wfsim.app/weapons/Epitaph), [Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime), [Euphona Prime](https://wfsim.app/weapons/Euphona_Prime), [Felarx](https://wfsim.app/weapons/Felarx), [Fluctus](https://wfsim.app/weapons/Fluctus), [Flux Rifle](https://wfsim.app/weapons/Flux_Rifle), [Fulmin](https://wfsim.app/weapons/Fulmin), [Fulmin Prime](https://wfsim.app/weapons/Fulmin_Prime), [Furis](https://wfsim.app/weapons/Furis), [Glaxion](https://wfsim.app/weapons/Glaxion), [Glaxion Vandal](https://wfsim.app/weapons/Glaxion_Vandal), [Gorgon](https://wfsim.app/weapons/Gorgon), [Gorgon Wraith](https://wfsim.app/weapons/Gorgon_Wraith), [Gotva Prime](https://wfsim.app/weapons/Gotva_Prime), [Grakata](https://wfsim.app/weapons/Grakata), [Grattler](https://wfsim.app/weapons/Grattler), [Harpak](https://wfsim.app/weapons/Harpak), [Hek](https://wfsim.app/weapons/Hek), [Helstrum](https://wfsim.app/weapons/Helstrum), [Hema](https://wfsim.app/weapons/Hema), [Higasa](https://wfsim.app/weapons/Higasa), [Hind](https://wfsim.app/weapons/Hind), [Hystrix](https://wfsim.app/weapons/Hystrix), [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime), [Imperator](https://wfsim.app/weapons/Imperator), [Imperator Vandal](https://wfsim.app/weapons/Imperator_Vandal), [Karak](https://wfsim.app/weapons/Karak), [Karak Wraith](https://wfsim.app/weapons/Karak_Wraith), [Kohm](https://wfsim.app/weapons/Kohm), [Kohmak](https://wfsim.app/weapons/Kohmak), [Komorex](https://wfsim.app/weapons/Komorex), [Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga), [Kuva Brakk](https://wfsim.app/weapons/Kuva_Brakk), [Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma), [Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr), [Kuva Drakgoon](https://wfsim.app/weapons/Kuva_Drakgoon), [Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler), [Kuva Hek](https://wfsim.app/weapons/Kuva_Hek), [Kuva Hind](https://wfsim.app/weapons/Kuva_Hind), [Kuva Karak](https://wfsim.app/weapons/Kuva_Karak), [Kuva Kohm](https://wfsim.app/weapons/Kuva_Kohm), [Kuva Quartakk](https://wfsim.app/weapons/Kuva_Quartakk), [Kuva Sobek](https://wfsim.app/weapons/Kuva_Sobek), [Kuva Twin Stubbas](https://wfsim.app/weapons/Kuva_Twin_Stubbas), [Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr), [Larkspur](https://wfsim.app/weapons/Larkspur), [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime), [Laser Rifle](https://wfsim.app/weapons/Laser_Rifle), [Laser Rifle Prime](https://wfsim.app/weapons/Prime_Laser_Rifle), [Mandonel](https://wfsim.app/weapons/Mandonel), [Mara Detron](https://wfsim.app/weapons/Mara_Detron), [MK1-Braton](https://wfsim.app/weapons/MK1-Braton), [MK1-Furis](https://wfsim.app/weapons/MK1-Furis), [MK1-Strun](https://wfsim.app/weapons/MK1-Strun), [Morgha](https://wfsim.app/weapons/Morgha), [Multron](https://wfsim.app/weapons/Multron), [Mutalist Quanta](https://wfsim.app/weapons/Mutalist_Quanta), [Nagantaka](https://wfsim.app/weapons/Nagantaka), [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime), [Ocucor](https://wfsim.app/weapons/Ocucor), [Panthera](https://wfsim.app/weapons/Panthera), [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime), [Paracyst](https://wfsim.app/weapons/Paracyst), [Phaedra](https://wfsim.app/weapons/Phaedra), [Phage](https://wfsim.app/weapons/Phage), [Phantasma](https://wfsim.app/weapons/Phantasma), [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime), [Prisma Burst Laser](https://wfsim.app/weapons/Prisma_Burst_Laser), [Prisma Dual Decurions](https://wfsim.app/weapons/Prisma_Dual_Decurions), [Prisma Gorgon](https://wfsim.app/weapons/Prisma_Gorgon), [Prisma Grakata](https://wfsim.app/weapons/Prisma_Grakata), [Prisma Tetra](https://wfsim.app/weapons/Prisma_Tetra), [Prisma Twin Gremlins](https://wfsim.app/weapons/Prisma_Twin_Gremlins), [Pyrana](https://wfsim.app/weapons/Pyrana), [Pyrana Prime](https://wfsim.app/weapons/Pyrana_Prime), [Quanta](https://wfsim.app/weapons/Quanta), [Quanta Vandal](https://wfsim.app/weapons/Quanta_Vandal), [Quartakk](https://wfsim.app/weapons/Quartakk), [Quatz](https://wfsim.app/weapons/Quatz), [Rauta](https://wfsim.app/weapons/Rauta), [Rauta Prime](https://wfsim.app/weapons/Rauta_Prime), [Reconifex](https://wfsim.app/weapons/Reconifex), [Sagek Prime](https://wfsim.app/weapons/Sagek_Prime), [Sancti Tigris](https://wfsim.app/weapons/Sancti_Tigris), [Secura Dual Cestra](https://wfsim.app/weapons/Secura_Dual_Cestra), [Shedu](https://wfsim.app/weapons/Shedu), [Sobek](https://wfsim.app/weapons/Sobek), [Soma](https://wfsim.app/weapons/Soma), [Soma Prime](https://wfsim.app/weapons/Soma_Prime), [Sonicor](https://wfsim.app/weapons/Sonicor), [Sporothrix](https://wfsim.app/weapons/Sporothrix), [Stinger](https://wfsim.app/weapons/Stinger), [Stradavar](https://wfsim.app/weapons/Stradavar), [Stradavar Prime](https://wfsim.app/weapons/Stradavar_Prime), [Strun](https://wfsim.app/weapons/Strun), [Strun Prime](https://wfsim.app/weapons/Strun_Prime), [Strun Wraith](https://wfsim.app/weapons/Strun_Wraith), [Stubba](https://wfsim.app/weapons/Stubba), [Supra](https://wfsim.app/weapons/Supra), [Supra Vandal](https://wfsim.app/weapons/Supra_Vandal), [Sweeper](https://wfsim.app/weapons/Sweeper), [Sweeper Prime](https://wfsim.app/weapons/Sweeper_Prime), [Synapse](https://wfsim.app/weapons/Synapse), [Tazicor](https://wfsim.app/weapons/Tazicor), [Telos Boltor](https://wfsim.app/weapons/Telos_Boltor), [Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron), [Tenet Detron](https://wfsim.app/weapons/Tenet_Detron), [Tenet Diplos](https://wfsim.app/weapons/Tenet_Diplos), [Tenet Flux Rifle](https://wfsim.app/weapons/Tenet_Flux_Rifle), [Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion), [Tenet Quanta](https://wfsim.app/weapons/Tenet_Quanta), [Tenet Spirex](https://wfsim.app/weapons/Tenet_Spirex), [Tenet Tetra](https://wfsim.app/weapons/Tenet_Tetra), [Tenora](https://wfsim.app/weapons/Tenora), [Tenora Prime](https://wfsim.app/weapons/Tenora_Prime), [Tetra](https://wfsim.app/weapons/Tetra), [Tigris](https://wfsim.app/weapons/Tigris), [Tigris Prime](https://wfsim.app/weapons/Tigris_Prime), [Torid](https://wfsim.app/weapons/Torid), [Trumna](https://wfsim.app/weapons/Trumna), [Trumna Prime](https://wfsim.app/weapons/Trumna_Prime), [Twin Grakatas](https://wfsim.app/weapons/Twin_Grakatas), [Twin Gremlins](https://wfsim.app/weapons/Twin_Gremlins), [Twin Kohmak](https://wfsim.app/weapons/Twin_Kohmak), [Twin Rogga](https://wfsim.app/weapons/Twin_Rogga), [Twin Vipers](https://wfsim.app/weapons/Twin_Vipers), [Twin Vipers Wraith](https://wfsim.app/weapons/Twin_Vipers_Wraith), [Vadarya Prime](https://wfsim.app/weapons/Vadarya_Prime), [Vaykor Hek](https://wfsim.app/weapons/Vaykor_Hek), [Velocitus](https://wfsim.app/weapons/Velocitus), [Velox](https://wfsim.app/weapons/Velox), [Velox Prime](https://wfsim.app/weapons/Velox_Prime), [Verglas](https://wfsim.app/weapons/Verglas), [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime), [Vesper 77](https://wfsim.app/weapons/Vesper_77), [Vinquibus](https://wfsim.app/weapons/vinquibus), [Viper](https://wfsim.app/weapons/Viper), [Viper Wraith](https://wfsim.app/weapons/Viper_Wraith), [Vondar](https://wfsim.app/weapons/Vondar), [Vulklok](https://wfsim.app/weapons/Vulklok), [Zarr](https://wfsim.app/weapons/Zarr), [Zenith](https://wfsim.app/weapons/Zenith), [Zhuge](https://wfsim.app/weapons/Zhuge), [Zhuge Prime](https://wfsim.app/weapons/Zhuge_Prime), [Zymos](https://wfsim.app/weapons/Zymos)

### W = 0.4 (Humanoid net 1.43× · 6 non-melee)

[Snipetron](https://wfsim.app/weapons/Snipetron), [Snipetron Vandal](https://wfsim.app/weapons/Snipetron_Vandal), [Vectis](https://wfsim.app/weapons/Vectis), [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime), [Vulkar](https://wfsim.app/weapons/Vulkar), [Vulkar Wraith](https://wfsim.app/weapons/Vulkar_Wraith)

### W = 0.5 (Humanoid net 1.33× · 89 non-melee)

[Acrid](https://wfsim.app/weapons/Acrid), [Akbolto](https://wfsim.app/weapons/Akbolto), [Akbolto Prime](https://wfsim.app/weapons/Akbolto_Prime), [Aklato](https://wfsim.app/weapons/Aklato), [Aklex](https://wfsim.app/weapons/Aklex), [Aklex Prime](https://wfsim.app/weapons/Aklex_Prime), [Akmagnus](https://wfsim.app/weapons/Akmagnus), [Akmagnus Prime](https://wfsim.app/weapons/Akmagnus_Prime), [Aksondol](https://wfsim.app/weapons/Aksondol), [Akvasto](https://wfsim.app/weapons/Akvasto), [Akvasto Prime](https://wfsim.app/weapons/Akvasto_Prime), [Ambassador](https://wfsim.app/weapons/Ambassador), [Arca Scisco](https://wfsim.app/weapons/Arca_Scisco), [Athodai](https://wfsim.app/weapons/Athodai), [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime), [Attica](https://wfsim.app/weapons/Attica), [Ballistica](https://wfsim.app/weapons/Ballistica), [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime), [Bolto](https://wfsim.app/weapons/Bolto), [Burston](https://wfsim.app/weapons/Burston), [Burston Prime](https://wfsim.app/weapons/Burston_Prime), [Catabolyst](https://wfsim.app/weapons/Catabolyst), [Coda Catabolyst](https://wfsim.app/weapons/Coda_Catabolyst), [Coda Tysis](https://wfsim.app/weapons/Coda_Tysis), [Cyngas](https://wfsim.app/weapons/Cyngas), [Despair](https://wfsim.app/weapons/Despair), [Dex Sybaris](https://wfsim.app/weapons/Dex_Sybaris), [EFV-8 Mars](https://wfsim.app/weapons/EFV-8_Mars), [Ferrox](https://wfsim.app/weapons/Ferrox), [Fusilai](https://wfsim.app/weapons/Fusilai), [Grimoire](https://wfsim.app/weapons/Grimoire), [Grinlok](https://wfsim.app/weapons/Grinlok), [Haalvu](https://wfsim.app/weapons/Haalvu), [Hikou](https://wfsim.app/weapons/Hikou), [Hikou Prime](https://wfsim.app/weapons/Hikou_Prime), [Knell](https://wfsim.app/weapons/Knell), [Knell Prime](https://wfsim.app/weapons/Knell_Prime), [Kraken](https://wfsim.app/weapons/Kraken), [Kunai](https://wfsim.app/weapons/Kunai), [Kuva Kraken](https://wfsim.app/weapons/Kuva_Kraken), [Laetum](https://wfsim.app/weapons/Laetum), [Lato](https://wfsim.app/weapons/Lato), [Lato Prime](https://wfsim.app/weapons/Lato_Prime), [Lato Vandal](https://wfsim.app/weapons/Lato_Vandal), [Latron](https://wfsim.app/weapons/Latron), [Latron Prime](https://wfsim.app/weapons/Latron_Prime), [Latron Wraith](https://wfsim.app/weapons/Latron_Wraith), [Lenz](https://wfsim.app/weapons/Lenz), [Lex](https://wfsim.app/weapons/Lex), [Lex Prime](https://wfsim.app/weapons/Lex_Prime), [Magnus](https://wfsim.app/weapons/Magnus), [Magnus Prime](https://wfsim.app/weapons/Magnus_Prime), [Marelok](https://wfsim.app/weapons/Marelok), [Mausolon](https://wfsim.app/weapons/Mausolon), [MK1-Kunai](https://wfsim.app/weapons/MK1-Kunai), [Onos](https://wfsim.app/weapons/Onos), [Pandero](https://wfsim.app/weapons/Pandero), [Pandero Prime](https://wfsim.app/weapons/Pandero_Prime), [Phenmor](https://wfsim.app/weapons/Phenmor), [Plinx](https://wfsim.app/weapons/Plinx), [Prisma Grinlok](https://wfsim.app/weapons/Prisma_Grinlok), [Prisma Lenz](https://wfsim.app/weapons/Prisma_Lenz), [Quellor](https://wfsim.app/weapons/Quellor), [Rakta Ballistica](https://wfsim.app/weapons/Rakta_Ballistica), [Riot-848](https://wfsim.app/weapons/Riot-848), [Sepulcrum](https://wfsim.app/weapons/Sepulcrum), [Sicarus](https://wfsim.app/weapons/Sicarus), [Sicarus Prime](https://wfsim.app/weapons/Sicarus_Prime), [Spira](https://wfsim.app/weapons/Spira), [Spira Prime](https://wfsim.app/weapons/Spira_Prime), [Steflos](https://wfsim.app/weapons/Steflos), [Steflos Prime](https://wfsim.app/weapons/Steflos_Prime), [Sybaris](https://wfsim.app/weapons/Sybaris), [Sybaris Prime](https://wfsim.app/weapons/Sybaris_Prime), [Telos Akbolto](https://wfsim.app/weapons/Telos_Akbolto), [Tenet Ferrox](https://wfsim.app/weapons/Tenet_Ferrox), [Tenet Plinx](https://wfsim.app/weapons/Tenet_Plinx), [Thornbak](https://wfsim.app/weapons/Thornbak), [Tiberon](https://wfsim.app/weapons/Tiberon), [Tiberon Prime](https://wfsim.app/weapons/Tiberon_Prime), [Tysis](https://wfsim.app/weapons/Tysis), [Vasto](https://wfsim.app/weapons/Vasto), [Vasto Prime](https://wfsim.app/weapons/Vasto_Prime), [Vaykor Marelok](https://wfsim.app/weapons/Vaykor_Marelok), [Veldt](https://wfsim.app/weapons/Veldt), [Zakti](https://wfsim.app/weapons/Zakti), [Zakti Prime](https://wfsim.app/weapons/Zakti_Prime), [Zylok](https://wfsim.app/weapons/Zylok), [Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)

### W = 1.0 (Humanoid net 1.00× · 27 non-melee)

[Acceltra](https://wfsim.app/weapons/Acceltra), [Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime), [Akarius](https://wfsim.app/weapons/Akarius), [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime), [Cernos](https://wfsim.app/weapons/Cernos), [Cernos Prime](https://wfsim.app/weapons/Cernos_Prime), [Cinta](https://wfsim.app/weapons/Cinta), [Daikyu](https://wfsim.app/weapons/Daikyu), [Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime), [Dread](https://wfsim.app/weapons/Dread), [Evensong](https://wfsim.app/weapons/Evensong), [Lanka](https://wfsim.app/weapons/Lanka), [Miter](https://wfsim.app/weapons/Miter), [MK1-Paris](https://wfsim.app/weapons/MK1-Paris), [Mutalist Cernos](https://wfsim.app/weapons/Mutalist_Cernos), [Nunchasa](https://wfsim.app/weapons/Nunchasa), [Opticor](https://wfsim.app/weapons/Opticor), [Opticor Vandal](https://wfsim.app/weapons/Opticor_Vandal), [Paris](https://wfsim.app/weapons/Paris), [Paris Prime](https://wfsim.app/weapons/Paris_Prime), [Perigale](https://wfsim.app/weapons/Perigale), [Perigale Prime](https://wfsim.app/weapons/Perigale_Prime), [Proboscis Cernos](https://wfsim.app/weapons/Proboscis_Cernos), [Rakta Cernos](https://wfsim.app/weapons/Rakta_Cernos), [Rubico](https://wfsim.app/weapons/Rubico), [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime), [Vulcax](https://wfsim.app/weapons/Vulcax)

### W = 1.5 (Humanoid net 0.80× · 1 non-melee)

[Neutralizer](https://wfsim.app/weapons/Neutralizer)

