> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/ko/mechanics/magnetic-electricity | Simulator: https://wfsim.app/ko/mechanics/magnetic-electricity#magnetic-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/magnetic-electricity | Reuse: https://wfsim.app/ko/reuse

# 자성 및 전기 상태 이상

- **다루는 속성**: **자성**(냉기 + 전기) · **전기**(기본 속성) · **가스**(공용 방사형 풀 모델)
- **전기 / 가스 타이머**: **0초** 즉시 첫 틱(`t = 0..5 s`, **6틱**), 단일 병합 틱 + **개별 6초 타이머**(갱신 없음)
- **자성 파괴 전 증폭**: 실드 및 오버가드 대상 1중첩 **+100%**, 추가 중첩당 `+25%`, 10중첩 최대 **+325%**(`4.25×`)
- **자성 파괴 기본값**: `Q = MaxPool × 0.5% × N`, `÷ (1 + max(W, 0) × V) × A` 정규화(**`W`가 낮을수록 높은 피해**)
- **상태 이상 피해**: 자성 파괴 강제 전기 DoT에 **제곱(`S²`)** 적용(1단계 1회 + 2단계 1회)
- **헤드샷 앵커 `L`**: 가장 최근 전기 / 가스 중첩이 **풀 전체**의 **`L = 1 + 헤드샷%`** 및 헤드샷 처치 판정을 결정


> [!TLDR] 한눈에 보기 — 자성·전기 빌드를 바꾸는 5가지 법칙
> * **자성 상태에서 실드/오버가드를 깨면 전기가 생성됩니다**: 자성 `N`중첩 상태에서 파괴하면 일회성 전기 파괴 패킷과 함께 일반 전기 상태 이상 1중첩이 대상의 공용 전기 풀에 강제 추가됩니다. 이때 **파괴한 무기의 모드만** 참조합니다(`+전기%`, 상태 이상 피해, 팩션, 상태 이상 지속시간; `+자성%`는 무효).
> * **고유 약점 보너스 `W`가 낮을수록 자성 파괴 피해가 더 큽니다**: `W`가 분모에 들어가기 때문에(인간형 기준 `2 ÷ (1 + W)`), `W = 0` 무기(**모든 근접무기**, **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**, **[앰프렉스](https://wfsim.app/weapons/Amprex)**)는 `W = 1.0` 무기(**[란카](https://wfsim.app/weapons/Lanka)**, **[루비코 프라임](https://wfsim.app/weapons/Rubico_Prime)**, **[나타루크](https://wfsim.app/weapons/Nataruk)**)보다 자성 파괴 피해가 **정확히 2배** 높습니다. 헤드샷 모드는 `W`를 바꾸지 않습니다.
> * **`+상태 이상 피해`는 자성 파괴 DoT에 이중 적용(`S²`)됩니다**: 1단계에서 `S`가 곱해지고, 2단계 강제 전기 중첩에서 `S`가 한 번 더 곱해져 **상태 이상 피해 `+90%`(`S = 1.9`)만으로 파괴 DoT 틱이 `3.61×`**로 뜁니다.
> * **가장 마지막 전기(또는 가스) 타격이 풀 전체의 헤드샷 보너스 `L`을 결정합니다**: 기존 헤드샷 시드는 그대로 유지되지만, 몸통 상태 이상이 단 1회라도 뒤에 붙으면 풀 전체의 2차 배율이 `L = 1.0`으로 떨어지고 헤드샷 처치 판정도 사라집니다. 반대로 자성 파괴 *뒤에* 헤드샷 전기 1회를 넣으면 거대한 파괴 시드 전체가 **`L = 1 + 헤드샷%`**으로 끌어올려집니다.
> * **전기는 화염처럼 지속시간이 갱신되지 않습니다**: 모든 중첩이 하나의 틱 숫자로 합쳐지지만 각 중첩은 자신의 6초 타이머가 끝나면 개별 소멸하며, 본체 약 3초 기절도 지속 중에는 갱신되지 않습니다.

## 핵심 공식

| 메커니즘 | 공식 / 상수 | 적용 범위 및 예외 |
| --- | --- | --- |
| **전기 중첩 시드** | `Seed_i = 0.5 × ModdedBase × Crit × HitPart_i × Faction × (1 + ElecMod) × S` | 발동 시점 스냅샷; 6초간 6틱(`t = 0..5 s`, 반경 3 m) |
| **전기 / 가스 틱** | `Tick(t) = (∑ Seed_i) × Faction × L_latest × Mitigation(t)` | `L_latest`는 **가장 최근** 중첩의 명중 부위(`1 + 헤드샷%` vs `1.0`) 적용 |
| **자성 파괴 전 증폭** | `+100%`(1중첩) + 추가 중첩당 `25%` → **10중첩 `+325%`** | 실드와 오버가드에만 곱연산(체력 미적용); 재생 차단 |
| **자성 파괴 1단계** | `Q = MaxPool × 0.5% × N` · `Packet1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`; 인간형 `(V=1, A=2)` → 순배율 **`2 ÷ (1 + W)`** |
| **자성 파괴 2단계** | 강제 전기 1중첩(몸통 판정, `L_latest = 1.0` 설정): `Tick = 0.5 × Packet1 × S × (1 + ElecMod) × F` | `+상태 이상 피해` **`S²` 이중 적용**; `+자성%` 무시 |

---

## 1. 자성과 전기가 하나의 파이프라인을 공유하는 이유

**전기**는 기본 속성이고 **자성**(냉기 + 전기)은 복합 속성이지만, 엔진 내부에서는 긴밀하게 결합되어 있습니다:

1. **자성 상태에서 실드나 오버가드를 파괴하면 전기가 직접 생성됩니다**: 일회성 순수 전기 파괴 패킷 1개 **+ 강제 일반 전기 상태 이상 1중첩**.
2. **둘 다 똑같은 통합 전기 풀에 합류합니다**: 강제 파괴 상태 이상은 기존 전기 풀의 틱 시계와 누적기를 공유하며, 동시에 풀 전체의 부위 앵커 `L`을 일시적으로 몸통(`1.0`)으로 되돌립니다.
3. **전기와 가스는 '2차 헤드샷 착탄 레이어'를 공유합니다**: 두 상태 이상은 틱 피해가 물리적 신체 부위에 착탄하는 유일한 DoT이므로, 전기의 최신 중첩 앵커 규칙을 이해하면 가스까지 함께 해결됩니다.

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

## 2. 전기 상태 이상(테슬라 연쇄)

### 기본 특성과 제3의 DoT 모델

Warframe의 DoT 상태 이상은 엔진상 **3가지** 서로 다른 모델을 사용하며, 전기(및 가스)는 3번 모델에 속합니다:

| 엔진 모델 | 해당 상태 이상 | 틱 표시 | 지속시간 타이머 |
| --- | --- | --- | --- |
| **1 · 독립형** | 베기, 독성 | 중첩마다 별도 숫자 표시 | 중첩마다 독립된 6초 타이머 |
| **2 · 병합 + 갱신** | 화염 | 초당 병합 틱 1개 | 새 중첩이 **기존 모든 중첩 지속시간 갱신** |
| **3 · 병합, 비갱신** | **전기, 가스** | 초당 병합 틱 1개 | **독립된 6초 타이머 — 이전 중첩 미갱신** |

전기 상태 이상의 고정 파라미터 5가지:
* **0초 지연(즉시 1틱)**: `t = 0, 1, 2, 3, 4, 5 s`에 틱 발생(기본 6초간 **6틱**; 상태 이상 지속시간이 크게 마이너스여도 `t = 0` 틱은 반드시 발동).
* **무제한 중첩** 및 숙주 주위 고정 **3 m** 방전 반경.
* **비갱신 약 3초 기절**: 상태 이상이 걸린 숙주만 기절합니다(3 m 주변 적은 피해만 적용). 기절 시간은 상태 이상 지속시간을 무시하며 **지속 중에는 갱신되지 않습니다**.

### 전기 피해 정확 공식

```text
Stack Seed S(i)   = Modded Base × Crit × Hit-Part × Faction × Status Damage S
Base Tick Damage  = 0.5 × (Σ S(i)) × (1 + Electricity Mod%) × Faction
Final Tick Damage = Base Tick Damage × Landing Multiplier L × Live Armor / Resistances / Viral
```

| 항 | 의미 |
| --- | --- |
| `Modded Base` | 기본 피해 × 기본 피해 모드만 적용(속성 모드 제외; 빔 무기는 병합 멀티샷 `M`과 현재 예열도 곱함) |
| `Hit-Part` | 몸통 `1.0` · 일반 머리 `3 × (1 + 헤드샷%)` (헤드샷 치명타는 치명타 피해 2배: `1 + k × (2×CD - 1)`) |
| `Faction` | `S(i)`에 1회, 풀 틱에 1회 — **두 번(`F²`)** 적용 |
| `L` | 풀이 머리 앵커일 때 `1 + 헤드샷%` · 몸통 앵커일 때 `1.0` |

### 2차 헤드샷 착탄 레이어 `L`과 최신 중첩 앵커

독성·화염·베기·폭발 틱은 신체 부위에 착탄하지 않으므로 헤드샷 보너스가 최초 시드에서 1회만 적용됩니다. **오직 전기와 가스 틱만 신체 부위에 착탄**하여, 머리 앵커 상태일 때 *통합 풀 전체*에 **`L = 1 + 헤드샷%`**을 한 번 더 곱합니다(데드헤드 아케인, 인카논 헤드샷 진화 포함; 약점 어큐이티류 모드 제외).

* **예시(헤드샷 피해 `+80%`)**: 일반 머리 타격 = `3 × 1.8 = 5.4×`. 독성/화염 헤드샷은 **`5.4×`**에 머물지만, 전기와 가스 헤드샷은 `5.4 × 1.8 =` **`9.72×`**에 도달합니다.
* **최신 중첩 앵커 규칙**:
  1. **기존 시드는 줄어들지 않음**: 이전에 생성된 헤드샷 또는 헤드샷 치명타 시드는 원래 스냅샷 값을 그대로 유지합니다.
  2. **가장 최근에 부여된 중첩이 풀 전체의 `L`과 헤드샷 처치 판정을 결정**: 머리 10중첩 뒤에 몸통 1중첩이 붙으면 풀 전체가 즉시 `L = 1.0`(헤드샷 처치 불가)으로 떨어지고, 몸통 10중첩 뒤에 머리 1중첩이 붙으면 11중첩 전체가 `L = 1 + 헤드샷%`으로 올라갑니다(치명타/처치 틱도 헤드샷 처치로 인정).
* **3 m 주변 방전**: 주변 적은 상태 이상 아이콘 없이 숙주의 통합 시드 전체(머리 시드 포함)를 받습니다. 주변 적에게 `L`이 추가 적용될지는 숙주의 최신 중첩 부위에서 주변 적의 가장 가까운 명중 부위까지의 3D 기하 구조에 따라 결정됩니다(머리 앵커 군중 자세 기준 약 **5%**; 평지의 몸통 앵커 또는 자성 파괴 방전은 **0%** / `L = 1.0`). 숙주가 사망하면 전기 방전은 즉시 멈춥니다.

> [!BUILD]
> 데드헤드를 쓰는 **[레이텀](https://wfsim.app/weapons/Laetum)**처럼 헤드샷 중심의 전기·가스 무기에서는 마지막 중첩을 반드시 머리에 남기세요. 똑같이 머리 2회 + 몸통 1회를 맞혀도 마지막 중첩이 머리인지 몸통인지에 따라 피해가 **`1.8×`** 차이 납니다.

#### 계산 예시: 머리/몸통 순서만으로 전기 틱이 1.8배 달라지는 경우

**설정**: **[레이텀](https://wfsim.app/weapons/Laetum)** 기본 형태(모딩 기본 피해 `160`, 기본 치명타 배수 `2.2×`), 헤드샷 `+80%`(`P = 5.4`, `L = 1.8`), 전기 `+200%`(`×3`), 무방어 대상.
중첩당 시드(`× 0.5`): 몸통 비치명타 **`80`** · 머리 비치명타 **`432`** · 머리 노란 치명타 **`1,900.8`**.

| 발동 순서 | 통합 풀 공식 | 표시 틱 | 헤드샷 처치 판정 |
| --- | --- | :---: | :---: |
| **머리 → 머리 → 몸통**(비치명타) | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **불가**(마지막 = 몸통) |
| **몸통 → 머리 → 머리**(비치명타) | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **가능**(마지막 = 머리) |
| **머리(치명타) → 머리 → 몸통** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **불가**(치명타 시드는 유지, `1.8×` 상실) |
| **몸통 → 몸통 → 머리(치명타)** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **가능**(풀 전체에 `1.8×` 적용) |

가스도 완전히 동일한 수식을 따릅니다.


---

## 3. 가스 vs. 전기 비교

가스(화염 + 독성)는 전기와 마찬가지로 **0초 즉시 첫 틱**, **병합 틱 / 독립 6초 타이머**, **최신 중첩 `L` 앵커**, **무기 처치 판정**을 공유하며 4가지 핵심 차이가 있습니다:

| 항목 | 전기 | 가스 |
| --- | --- | --- |
| **속성 모드 스케일링** | **있음** — `(1 + 전기%)` | **없음** — 화염 및 독성 모드 무시 |
| **중첩 상한 및 반경** | **무제한** · 고정 **3 m** | **10중첩** · **3 m** + 중첩당 `0.3 m`(최대 **6 m**) |
| **숙주 사망 후** | 방전 즉시 소멸 | **가스 구름이 자리에 남아 끝까지 틱 유지** |
| **군중 제어** | 숙주 약 3초 기절(비갱신) | 없음 |

---

## 4. 자성 상태 이상과 2단계 파괴 발동

자성 상태 이상은 **파괴 전 피해 증폭**과 **2단계 파괴 폭발**이라는 두 단계로 해결됩니다.


### 1단계: 파괴 전(자성 교란 중첩)
* **지속시간 및 상한**: 중첩당 **6초**, 최대 **10중첩**(모든 출처 합산 선입선출 교체).
* **실드 및 오버가드 배율**: 1중첩 **+100%**(`2.00×`), 추가 중첩당 **+25%**, **10중첩 최대 +325%(`4.25×`)**; 실드 자연 재생도 차단합니다. 실드와 오버가드에만 적용되며 체력에는 적용되지 않습니다.

### 2단계: 파괴 순간(4단계 공식)

자성 `N`중첩(`1 ≤ N ≤ 10`)이 걸린 대상의 실드 또는 오버가드가 깨지는 순간, 엔진은 **`N`을 스냅샷**하고 **모든 보정치(`W`, `+전기%`, 상태 이상 피해, 상태 이상 지속시간, 팩션)를 파괴를 일으킨 무기에 귀속**시킵니다(다른 프라이머 무기가 자성 10중첩을 걸었더라도 동일):

```text
Step 1 · Raw Source:        Q = Max Shield or Overguard × 0.5% × N
Step 2 · Weakness Norm:     Norm = Q ÷ (1 + max(W, 0) × V)
                            Break Base Seed = Norm × S (1st) × Target Factor A × Final Buff
Step 3 · Stage 1 Packet:    Packet1 = Break Base Seed × Faction × Armor / Resistances
Step 4 · Stage 2 Elec Proc: Forced Seed = Break Base Seed × S (2nd → S²) × Faction
```

* **1단계(일회성 파괴 패킷)**: 몸통 고정, 치명타 불가, 헤드샷 보너스 및 `+자성%` 무시, 전기 *상태 이상* 면역 적에게도 피해가 들어가며, 오버가드 파괴 패킷이 아래 실드까지 깨뜨리면 **2차 자성 파괴로 연쇄**됩니다.
* **2단계(강제 전기 상태 이상 — `S²` 이중 적용)**: 공용 전기 풀에 일반 전기 1중첩을 추가합니다(`0초` 첫 틱, `6초`, `3 m` 방전). Step 2와 Step 4에서 `S`가 두 번 곱해지므로 **상태 이상 피해가 DoT에 제곱(`S²`)**으로 적용됩니다(`+90%` 상태 이상 피해 `S = 1.9`는 파괴 DoT 틱을 **`3.61×`**로 증폭). 파괴 무기의 **`+전기%`**, 상태 이상 지속시간, 팩션(`F²`)을 쓰며 `+자성%`는 무시합니다.

### 고유 약점(`W`) 무기 5개 등급 전체 정리

**`W`**는 모든 무기의 기본 프로필에 내장된 숨겨진 고유 수치입니다(인카논 형태와 보조 발사가 그대로 계승하며 **헤드샷 모드·데드헤드·진화에 전혀 영향받지 않음**). `W`가 분모 `1 + max(W, 0) × V`에 들어가므로 **`W`가 낮을수록 자성 파괴 피해가 커집니다**:

```text
Magnetic Break Humanoid Multiplier  2 / (1 + W)   (lower W = higher break damage)
  W = 0.0  [####################]  2.00x Q  (10.0% pool @ 10 stacks) — All Melee, Kuva Nukor, Amprex
  W = 0.2  [################    ]  1.67x Q  ( 8.3% pool @ 10 stacks) — Torid, Phantasma, Tenet Cycron
  W = 0.4  [##############      ]  1.43x Q  ( 7.1% pool @ 10 stacks) — Vectis / Vulkar / Snipetron
  W = 0.5  [#############       ]  1.33x Q  ( 6.7% pool @ 10 stacks) — Laetum, Burston, Phenmor
  W = 1.0  [##########          ]  1.00x Q  ( 5.0% pool @ 10 stacks) — Lanka, Rubico, Nataruk, Akarius
```

| 고유 `W` | 인간형 배율 `2÷(1+W)` | 10중첩 풀 비율 | 무기군 패턴 및 대표 무기 |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **모든 근접무기**(**[글레이브 프라임](https://wfsim.app/weapons/Glaive_Prime)**, **[조리스](https://wfsim.app/weapons/Xoris)**, **[하모니](https://wfsim.app/weapons/Harmony)**, **[헤이트](https://wfsim.app/weapons/Hate)**, **[오키나 프라임](https://wfsim.app/weapons/Okina_Prime)**), 대부분 아크건(**[그라틀러](https://wfsim.app/weapons/Grattler)**, **[임페라토르 반달](https://wfsim.app/weapons/Imperator_Vandal)**, **[쿠바 아얀가](https://wfsim.app/weapons/Kuva_Ayanga)**, **[코르바스 프라임](https://wfsim.app/weapons/Corvas_Prime)**), 비약점 빔/런처(**[앰프렉스](https://wfsim.app/weapons/Amprex)**, **[이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)**, **[테넷 아르카 플라즈모어](https://wfsim.app/weapons/Tenet_Arca_Plasmor)**, **[쿠바 오그리스](https://wfsim.app/weapons/Kuva_Ogris)**, **[쿠바 톤코어](https://wfsim.app/weapons/Kuva_Tonkor)**, **[테넷 엔보이](https://wfsim.app/weapons/Tenet_Envoy)**, **[스탈타](https://wfsim.app/weapons/Stahlta)**, **[스커지 프라임](https://wfsim.app/weapons/Scourge_Prime)**, **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**, **[아토모스](https://wfsim.app/weapons/Atomos)**, **[감마코어](https://wfsim.app/weapons/Gammacor)**, **[콤프렛사 프라임](https://wfsim.app/weapons/Kompressa_Prime)**, **[스펙트라 반달](https://wfsim.app/weapons/Spectra_Vandal)**, **[코다 폭스](https://wfsim.app/weapons/Coda_Pox)**, **[프리즈마 앙스트럼](https://wfsim.app/weapons/Prisma_Angstrum)**) |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | 자동 소총, 산탄총, 전자동 권총, 센티넬 무기(**[토리드](https://wfsim.app/weapons/Torid)**, **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**, **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**, **[보어 프라임](https://wfsim.app/weapons/Boar_Prime)**, **[스트런 프라임](https://wfsim.app/weapons/Strun_Prime)**, **[펠락스](https://wfsim.app/weapons/Felarx)**, **[세도 프라임](https://wfsim.app/weapons/Cedo_Prime)**, **[쿠바 소벡](https://wfsim.app/weapons/Kuva_Sobek)**, **[쿠바 브람마](https://wfsim.app/weapons/Kuva_Bramma)**, **[쿠바 자르](https://wfsim.app/weapons/Kuva_Zarr)**, **[쿠바 차쿠르](https://wfsim.app/weapons/Kuva_Chakkhurr)**, **[브래튼 프라임](https://wfsim.app/weapons/Braton_Prime)**, **[볼터 프라임](https://wfsim.app/weapons/Boltor_Prime)**, **[소마 프라임](https://wfsim.app/weapons/Soma_Prime)**, **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)**, **[오큐코어](https://wfsim.app/weapons/Ocucor)**, **[퓨리스](https://wfsim.app/weapons/Furis)**, **[듀얼 톡소시스트](https://wfsim.app/weapons/Dual_Toxocyst)**, **[에피타프 프라임](https://wfsim.app/weapons/Epitaph_Prime)**, **[베르글라 프라임](https://wfsim.app/weapons/Verglas_Prime)**, **[헬스트럼](https://wfsim.app/weapons/Helstrum)**) |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **클래식 저격총 정확히 6종**: **[벡티스](https://wfsim.app/weapons/Vectis) / [벡티스 프라임](https://wfsim.app/weapons/Vectis_Prime)**, **[불카](https://wfsim.app/weapons/Vulkar) / [불카 레이스](https://wfsim.app/weapons/Vulkar_Wraith)**, **[스나이프트론](https://wfsim.app/weapons/Snipetron) / [스나이프트론 반달](https://wfsim.app/weapons/Snipetron_Vandal)** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | 반자동/점사 소총, 정밀 권총, 투척 단검(**[펜모어](https://wfsim.app/weapons/Phenmor)**, **[버스튼 프라임](https://wfsim.app/weapons/Burston_Prime)**, **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)**, **[시바리스 프라임](https://wfsim.app/weapons/Sybaris_Prime)**, **[티버론 프라임](https://wfsim.app/weapons/Tiberon_Prime)**, **[렌즈](https://wfsim.app/weapons/Lenz)**, **[페록스](https://wfsim.app/weapons/Ferrox)**, **[레이텀](https://wfsim.app/weapons/Laetum)**, **[렉스 프라임](https://wfsim.app/weapons/Lex_Prime)**, **[시카루스 프라임](https://wfsim.app/weapons/Sicarus_Prime)**, **[넬 프라임](https://wfsim.app/weapons/Knell_Prime)**, **[테넷 플링크스](https://wfsim.app/weapons/Tenet_Plinx)**, **[코다 카타볼리스트](https://wfsim.app/weapons/Coda_Catabolyst)**, **[아쏘다이 프라임](https://wfsim.app/weapons/Athodai_Prime)**, **[그리모어](https://wfsim.app/weapons/Grimoire)**, **[메어락](https://wfsim.app/weapons/Marelok)**, **[머솔론](https://wfsim.app/weapons/Mausolon)**, **[싱가스](https://wfsim.app/weapons/Cyngas)**) |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | 활, 상위 저격총/레일건 및 일부 폭발 예외 무기(**[란카](https://wfsim.app/weapons/Lanka)**, **[루비코](https://wfsim.app/weapons/Rubico) / [루비코 프라임](https://wfsim.app/weapons/Rubico_Prime)**, **[페리게일 프라임](https://wfsim.app/weapons/Perigale_Prime)**, **[옵티코어 반달](https://wfsim.app/weapons/Opticor_Vandal)**, **[나타루크](https://wfsim.app/weapons/Nataruk)**, **[드레드](https://wfsim.app/weapons/Dread)**, **[패리스 프라임](https://wfsim.app/weapons/Paris_Prime)**, **[세르노스 프라임](https://wfsim.app/weapons/Cernos_Prime)**, **[다이큐 프라임](https://wfsim.app/weapons/Daikyu_Prime)**, **[신타](https://wfsim.app/weapons/Cinta)**, **[마이터](https://wfsim.app/weapons/Miter)**, **[액셀트라 프라임](https://wfsim.app/weapons/Acceltra_Prime)**, **[아카리우스 프라임](https://wfsim.app/weapons/Akarius_Prime)**) |

**대상별 약점 계수 `(V, A)`**:
* **표준 인간형**(헤비 거너, 크루맨, 스락스, 레거사이트): `V = 1.0, A = 2.0` → `W = 0.0`과 `W = 1.0` 사이에 정확히 `2×` 격차.
* **데몰리셔 디바우어러**: `V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)`(5개 등급 모두 `2.00 × Q`의 5% 이내로 수렴).
* **테크롯 바바우 및 어콜라이트**: 정규화 생략 → `W`와 무관하게 고정 **`1.00 × Q`**.

### 헤드샷 전기 풀과의 상호작용

2단계 강제 전기 중첩은 **몸통 타격**으로 공용 풀에 들어가기 때문에:
1. 파괴 직후 기존 머리 앵커 전기 풀이 일시적으로 `L = 1.0`으로 내려갑니다(기존 머리 시드는 유지).
2. 파괴 후 **일반 헤드샷 전기 상태 이상을 1회만 적중**시키면 풀 전체가 다시 `L = 1 + 헤드샷%`으로 전환되어, **실드/오버가드 비례로 생성된 거대한 자성 파괴 시드까지 헤드샷 보너스로 증폭**됩니다.

> [!BUILD]
> 강철의 길 엑시무스 오버가드 상대로 자성 파괴 피해를 극대화하려면 **`W = 0.0` 또는 `W = 0.2`** 무기에 **`+상태 이상 피해`(`S²`)**와 **`+전기%`**를 챙기세요(더 큰 파괴 피해를 노리고 `+자성%`를 올릴 필요는 없습니다). 데드헤드 빌드라면 파괴 직후 헤드샷 전기 1발을 추가하면 폭발적인 시너지가 납니다.

---

## 5. 단계별 계산 예시

#### 단계별 오버가드 파괴: 레이텀(W=0.5) 노모딩 → S² + 팩션 + 파괴 후 헤드샷 앵커

**대상**: 강철의 길 Lv50 커럽티드 헤비 거너 엑시무스(방어력 완전 제거, 최대 오버가드 **`103,623`**, `V=1, A=2`), **자성 10중첩**.
**파괴 무기**: **[레이텀](https://wfsim.app/weapons/Laetum)**(`W = 0.5`, 헤드샷 `+80%`, 자성 `+200%`).

1. **원본 값**: `Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **약점 정규화**: `5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **단계별 증폭 과정**:
   * **기본 상태**(전기·S·팩션 없음): 1단계 **`6,908`** · 2단계 틱 **`3,454`**(6틱 합계 `20,724`; 자성 `+200%`와 헤드샷 `+80%`는 이 단계에서 0% 영향).
   * **전기 `+165%`**: 1단계는 여전히 **`6,908`** · 2단계 틱 `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**.
   * **상태 이상 피해 `+90%`(`S = 1.9`) 추가**: 1단계 **`13,126`**(`1× S`) · 2단계 틱 **`33,044`**(`9,153` 대비 `1.9² = 3.61×`).
   * **팩션 `+55%`(`F = 1.55`) 추가**: 1단계 **`20,345`** · 2단계 틱 **`79,387`**(`F²`).
   * **방어력 `900` 존재 시**(피해 감소 `51.96%`, `× 0.4804`): 1단계 **`9,774`** · 2단계 틱 **`38,138`**.
   * **방어력 제거 + 파괴 후 헤드샷 전기 1회(`L = 1.8`)**: 파괴 시드 단독으로 틱당 **`142,897`**까지 상승.


#### 5개 W 등급 전체 비교: 강철의 길 Lv100 크루맨 실드 파괴(최대 실드 19,157 · 10중첩 · Q = 957.85)

| 파괴 무기 등급 | 정규화 `Q÷(1+W)` | 노모딩 1단계 | 노모딩 전기 틱 | `+165% 전기 +90% S`: 1단계 | `+165% 전기 +90% S`: 틱(`S²`) | `W=1.0` 대비 배율 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**: **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)** / **[글레이브 프라임](https://wfsim.app/weapons/Glaive_Prime)** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**: **[토리드](https://wfsim.app/weapons/Torid)** / **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**: **[벡티스 프라임](https://wfsim.app/weapons/Vectis_Prime)** / **[불카 레이스](https://wfsim.app/weapons/Vulkar_Wraith)** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**: **[레이텀](https://wfsim.app/weapons/Laetum)** / **[버스튼 프라임](https://wfsim.app/weapons/Burston_Prime)** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**: **[란카](https://wfsim.app/weapons/Lanka)** / **[루비코 프라임](https://wfsim.app/weapons/Rubico_Prime)** / **[나타루크](https://wfsim.app/weapons/Nataruk)** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

레벨별·1중첩 교차 검증: **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**(`W = 0`, 10중첩)는 Lv80(실드 `16,128`)에서 `806`, **실드 디스럽션** `-18%`(실드 `13,225`) 적용 시 `661`, Lv100(`19,157`)에서 `958`, Lv120(`21,948`)에서 `1,097` 틱이 발생합니다. 실드 `14,789` 크루맨 대상 1중첩(`Q = 73.95`)에서는 **[감마코어](https://wfsim.app/weapons/Gammacor)**(`W = 0`) **`74`** vs **[란카](https://wfsim.app/weapons/Lanka)**(`W = 1.0`) **`37`**(실드 `18,486` 엘리트 크루맨은 `92` vs `46`)입니다.


#### 대상 유형별 비교(인간형 vs. 데몰리셔 디바우어러 vs. 바바우/어콜라이트 · 풀 10만 · 방어력 900)

**설정**: 실드/오버가드 `100,000`, 자성 10중첩(`Q = 5,000`), 전기 `+165%`, 상태 이상 피해 `+90%`(`S = 1.9`), 팩션 `+55%`(`1.55`), 헤드샷 `+80%`(`L = 1.8`), 방어력 `900`(`× 0.4804`).

| 대상 유형 `(V, A)` | 무기 `W` | 정규화 | 1단계(방어 후) | 2단계 몸통 틱 | 파괴 후 헤드 앵커(`L=1.8`) |
| --- | :---: | :---: | :---: | :---: | :---: |
| **표준 인간형**(`V=1.0, A=2.0`) | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| 동일 | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| 동일 | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **데몰리셔 디바우어러**(`V=0.05, A=2.0`) | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **테크롯 바바우 / 어콜라이트**(`1.0 × Q`) | 모든 `W` | 5,000 *(×1)* | **7,074** | **27,603** | **49,686** |


---

## 6. 빠른 비교표

| 항목 | 자성(교란 + 파괴) | 전기(테슬라 연쇄) | 가스(가스 구름) |
| --- | --- | --- | --- |
| **속성 구성** | 냉기 + 전기 | 기본 속성(전기) | 화염 + 독성 |
| **첫 틱 및 지속시간** | 즉시 패킷 + `0 s` 강제 전기(`6 s`) | **`0 s`**(`0..5 s`, 6틱) | **`0 s`**(`0..5 s`, 6틱) |
| **중첩 상한** | `10`중첩(선입선출) | **무제한** | **`10`중첩** |
| **타이머 모델** | 파괴 시 `N` 스냅샷; 전기 풀 합류 | 병합 틱, 개별 타이머(비갱신) | 병합 틱, 개별 타이머(비갱신) |
| **속성 모드 스케일링** | 자성% 무시; **파괴 무기의 전기% 적용** | **적용** `(1 + 전기%)` | **미적용**(화염·독성 무시) |
| **상태 이상 피해** | 패킷 `1×`, 강제 전기 **`S²` 이중 적용** | `1×`(`S`) | `1×`(`S`) |
| **고유 약점 `W`** | **반비례**: 인간형 `2÷(1+W)` | 없음 | 없음 |
| **2차 착탄 레이어 `L`** | 몸통으로 진입; 최신 전기 중첩이 앵커 결정 | **적용**(최신 중첩이 풀 전체 결정) | **적용**(최신 중첩이 풀 전체 결정) |
| **범위 및 사망 시** | 3 m 방전 계승; 사망 시 소멸 | 고정 **3 m**; 숙주 사망 시 소멸 | **3 m → 6 m**; **숙주 사망 후 유지** |
| **군중 제어 / 유틸** | 실드/오버가드 `+100%–+325%`, 재생 차단 | 숙주 약 3초 기절(**비갱신**) | 없음 |

---

## 7. 흔한 오해 vs. 실제 메커니즘

> [!MYTH]
> **Myth**: 자성 파괴는 모든 무기에서 똑같이 최대 실드/오버가드의 중첩당 3% 피해를 준다.
> **Reality**: 기본 계수는 **중첩당 0.5%**이며, `1 + max(W, 0) × V`로 나눈 뒤 대상 약점 계수 `A`를 곱합니다. 인간형 기준(`2 ÷ (1 + W)`) **`W = 0` 무기(모든 근접무기, [쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor))가 `W = 1.0` 무기([란카](https://wfsim.app/weapons/Lanka), [루비코 프라임](https://wfsim.app/weapons/Rubico_Prime))의 정확히 2배** 피해를 줍니다.

> [!MYTH]
> **Myth**: 데드헤드나 헤드샷 모드를 장착하면 `W`가 커져서 자성 파괴 피해가 오히려 줄어든다.
> **Reality**: `W`는 어떤 모드·아케인·진화로도 바뀌지 않는 고정 고유 능력치입니다. 헤드샷 피해는 자성 파괴를 절대 낮추지 않으며, 파괴 후 헤드샷 전기 1회로 풀을 `L`에 앵커링하면 오히려 크게 증폭시킵니다.

> [!MYTH]
> **Myth**: 자성 파괴는 자성을 걸어 둔 프라이머 무기의 모드를 따르고 `+자성%`에 비례한다.
> **Reality**: 모든 능력치는 **실드나 오버가드를 깨뜨린 무기**에서 가져옵니다. 2단계는 `+자성%`를 무시하고 파괴 무기의 **`+전기%`**, 상태 이상 지속시간, 팩션, 상태 이상 피해만 적용합니다.

> [!MYTH]
> **Myth**: 상태 이상 피해는 자성 파괴 전기 상태 이상에 한 번만 적용된다.
> **Reality**: 1단계에서 `S`가 1회 곱해지고, 2단계 강제 전기 상태 이상에서 `S`가 한 번 더 곱해져 **`S²` 제곱 스케일링**이 발생합니다(`+90%` 상태 이상 피해 = 틱 피해 `3.61×`).

> [!MYTH]
> **Myth**: 전기는 화염처럼 지속시간과 기절이 무한 갱신된다.
> **Reality**: 전기는 화면에 하나의 숫자로 병합되어 표시될 뿐, **각 중첩은 각자의 6초 타이머가 끝나면 소멸**하며 약 3초 기절도 **지속 중에는 갱신되지 않습니다**.

> [!MYTH]
> **Myth**: 헤드샷 이후 몸통을 맞혀도 앞서 쌓아 둔 헤드샷 전기·가스 중첩에는 영향이 없다.
> **Reality**: 기존 헤드샷 시드 값은 그대로 남지만, **가장 최근 중첩의 명중 부위가 풀 전체의 2차 착탄 배율 `L`과 헤드샷 처치 판정을 즉시 덮어씁니다**(`머리 → 머리 → 몸통`과 `몸통 → 머리 → 머리`는 `1 + 헤드샷%`만큼 차이 납니다).

## Appendix: Complete Weapon Native Weakpoint (W) Index

### W = 0.0 (Humanoid net 2.00× · 87 non-melee + all 229 melee)

[Adarza Claws](https://wfsim.app/weapons/Adarza_Claws), [Chesa Claws](https://wfsim.app/weapons/Chesa_Claws), [Crescent Claws](https://wfsim.app/weapons/Crescent_Claws), [Helminth Claws](https://wfsim.app/weapons/Helminth_Claws), [Huras Claws](https://wfsim.app/weapons/Huras_Claws), [Lizzie](https://wfsim.app/weapons/Lizzie), [Medjay Claws](https://wfsim.app/weapons/Medjay_Claws), [Panzer Claws](https://wfsim.app/weapons/Panzer_Claws), [Pharaoh Claws](https://wfsim.app/weapons/Pharaoh_Claws), [Raksa Claws](https://wfsim.app/weapons/Raksa_Claws), [Sahasa Claws](https://wfsim.app/weapons/Sahasa_Claws), [Sly Claws](https://wfsim.app/weapons/Sly_Claws), [Smeeta Claws](https://wfsim.app/weapons/Smeeta_Claws), [Sunika Claws](https://wfsim.app/weapons/Sunika_Claws), [Vasca Claws](https://wfsim.app/weapons/Vasca_Claws), [Venari Claws](https://wfsim.app/weapons/Venari_Claws), [Venari Prime Claws](https://wfsim.app/weapons/Venari_Prime_Claws), [Vizier Claws](https://wfsim.app/weapons/Vizier_Claws), [가루다 탈론즈](https://wfsim.app/weapons/Garuda_Talons), [가루다 프라임 탈론즈](https://wfsim.app/weapons/Garuda_Prime_Talons), [감마코어](https://wfsim.app/weapons/Gammacor), [글로리](https://wfsim.app/weapons/Glory), [녹투아](https://wfsim.app/weapons/Noctua), [뉴코어](https://wfsim.app/weapons/Nukor), [데저트 윈드](https://wfsim.app/weapons/Desert_Wind), [덱스 픽시아](https://wfsim.app/weapons/Dex_Pixia), [디와타](https://wfsim.app/weapons/Diwata), [디컨스트럭터](https://wfsim.app/weapons/Deconstructor), [디컨스트럭터 프라임](https://wfsim.app/weapons/Deconstructor_Prime), [랜드슬라이드 피스트](https://wfsim.app/weapons/Landslide_Fists), [레귤레이터즈](https://wfsim.app/weapons/Regulators), [발키르 탈론즈](https://wfsim.app/weapons/Valkyr_Talons), [베일파이어 차저](https://wfsim.app/weapons/Balefire_Charger), [사이노이드 감마코어](https://wfsim.app/weapons/Synoid_Gammacor), [사이노이드 시뮬러](https://wfsim.app/weapons/Synoid_Simulor), [사이오티드](https://wfsim.app/weapons/Scyotid), [생티 캐스타나스](https://wfsim.app/weapons/Sancti_Castanas), [섀도우 클로](https://wfsim.app/weapons/Shadow_Claws), [섀도우 클론](https://wfsim.app/weapons/Shadow_Clones), [섀터드 래쉬](https://wfsim.app/weapons/Shattered_Lash), [세큐라 펜타](https://wfsim.app/weapons/Secura_Penta), [스커지](https://wfsim.app/weapons/Scourge), [스커지 프라임](https://wfsim.app/weapons/Scourge_Prime), [스탈타](https://wfsim.app/weapons/Stahlta), [스태티코어](https://wfsim.app/weapons/Staticor), [스터그](https://wfsim.app/weapons/Stug), [스펙트라](https://wfsim.app/weapons/Spectra), [스펙트라 반달](https://wfsim.app/weapons/Spectra_Vandal), [시뮬러](https://wfsim.app/weapons/Simulor), [시어](https://wfsim.app/weapons/Seer), [아르카 플라즈모어](https://wfsim.app/weapons/Arca_Plasmor), [아르테미스 보우](https://wfsim.app/weapons/Artemis_Bow), [아에그리트](https://wfsim.app/weapons/Aegrit), [아이언 스태프](https://wfsim.app/weapons/Iron_Staff), [아토모스](https://wfsim.app/weapons/Atomos), [아펜티스](https://wfsim.app/weapons/Afentis), [아펜티스 프라임](https://wfsim.app/weapons/Afentis_Prime), [앙스트럼](https://wfsim.app/weapons/Angstrum), [앰프렉스](https://wfsim.app/weapons/Amprex), [엑설지스](https://wfsim.app/weapons/Exergis), [엠볼리스트](https://wfsim.app/weapons/Embolist), [오그리스](https://wfsim.app/weapons/Ogris), [윕클로](https://wfsim.app/weapons/Whipclaw), [이그니스](https://wfsim.app/weapons/Ignis), [이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith), [익절티드 블레이드](https://wfsim.app/weapons/Exalted_Blade), [자블락](https://wfsim.app/weapons/Javlok), [카민 펜타](https://wfsim.app/weapons/Carmine_Penta), [칸타레](https://wfsim.app/weapons/Cantare), [캐스타나스](https://wfsim.app/weapons/Castanas), [컬스타](https://wfsim.app/weapons/Kulstar), [코다 폭스](https://wfsim.app/weapons/Coda_Pox), [코어크래커](https://wfsim.app/weapons/Corecracker), [콤프렛사](https://wfsim.app/weapons/Kompressa), [콤프렛사 프라임](https://wfsim.app/weapons/Kompressa_Prime), [쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor), [쿠바 시어](https://wfsim.app/weapons/Kuva_Seer), [쿠바 오그리스](https://wfsim.app/weapons/Kuva_Ogris), [쿠바 톤코어](https://wfsim.app/weapons/Kuva_Tonkor), [탈론즈](https://wfsim.app/weapons/Talons), [테넷 아르카 플라즈모어](https://wfsim.app/weapons/Tenet_Arca_Plasmor), [테넷 엔보이](https://wfsim.app/weapons/Tenet_Envoy), [톤코어](https://wfsim.app/weapons/Tonkor), [퍼게이터 1](https://wfsim.app/weapons/Purgator_1), [펜타](https://wfsim.app/weapons/Penta), [폭스](https://wfsim.app/weapons/Pox), [프리즈마 앙스트럼](https://wfsim.app/weapons/Prisma_Angstrum)

### W = 0.2 (Humanoid net 1.67× · 214 non-melee)

[AX-52](https://wfsim.app/weapons/AX-52), [EFV-5 주피터](https://wfsim.app/weapons/EFV-5_Jupiter), [MK1 스트런](https://wfsim.app/weapons/MK1-Strun), [MK1 퓨리스](https://wfsim.app/weapons/MK1-Furis), [MK1-브래튼](https://wfsim.app/weapons/MK1-Braton), [고르곤](https://wfsim.app/weapons/Gorgon), [고르곤 레이스](https://wfsim.app/weapons/Gorgon_Wraith), [고트바 프라임](https://wfsim.app/weapons/Gotva_Prime), [그라카타](https://wfsim.app/weapons/Grakata), [그라틀러](https://wfsim.app/weapons/Grattler), [글랙시온](https://wfsim.app/weapons/Glaxion), [글랙시온 반달](https://wfsim.app/weapons/Glaxion_Vandal), [나간타카](https://wfsim.app/weapons/Nagantaka), [나간타카 프라임](https://wfsim.app/weapons/Nagantaka_Prime), [데라](https://wfsim.app/weapons/Dera), [데라 반달](https://wfsim.app/weapons/Dera_Vandal), [데스 머신 라이플](https://wfsim.app/weapons/Deth_Machine_Rifle), [데스 머신 라이플 프라임](https://wfsim.app/weapons/Deth_Machine_Rifle_Prime), [데트론](https://wfsim.app/weapons/Detron), [덱스 퓨리스](https://wfsim.app/weapons/Dex_Furis), [듀얼 데큐리온](https://wfsim.app/weapons/Dual_Decurion), [듀얼 세스트라](https://wfsim.app/weapons/Dual_Cestra), [듀얼 코다 톡시카](https://wfsim.app/weapons/Dual_Coda_Torxica), [듀얼 톡소시스트](https://wfsim.app/weapons/Dual_Toxocyst), [드락군](https://wfsim.app/weapons/Drakgoon), [라우타](https://wfsim.app/weapons/Rauta), [라우타 프라임](https://wfsim.app/weapons/Rauta_Prime), [라크스퍼](https://wfsim.app/weapons/Larkspur), [라크스퍼 프라임](https://wfsim.app/weapons/Larkspur_Prime), [레이저 라이플](https://wfsim.app/weapons/Laser_Rifle), [리코니펙스](https://wfsim.app/weapons/Reconifex), [마라 데트론](https://wfsim.app/weapons/Mara_Detron), [만도넬](https://wfsim.app/weapons/Mandonel), [멀트론](https://wfsim.app/weapons/Multron), [모르가](https://wfsim.app/weapons/Morgha), [뮤탈리스트 콴타](https://wfsim.app/weapons/Mutalist_Quanta), [바다르야 프라임](https://wfsim.app/weapons/Vadarya_Prime), [바스무](https://wfsim.app/weapons/Basmu), [바이퍼](https://wfsim.app/weapons/Viper), [바이퍼 레이스](https://wfsim.app/weapons/Viper_Wraith), [바자](https://wfsim.app/weapons/Baza), [바자 프라임](https://wfsim.app/weapons/Baza_Prime), [바타코어](https://wfsim.app/weapons/Battacor), [버스트 레이저](https://wfsim.app/weapons/Burst_Laser), [버스트 레이저 프라임](https://wfsim.app/weapons/Burst_Laser_Prime), [버즐락](https://wfsim.app/weapons/Buzlok), [베르글라](https://wfsim.app/weapons/Verglas), [베르글라 프라임](https://wfsim.app/weapons/Verglas_Prime), [베스퍼 77](https://wfsim.app/weapons/Vesper_77), [베이코어 헥](https://wfsim.app/weapons/Vaykor_Hek), [벨로시투스](https://wfsim.app/weapons/Velocitus), [벨록스](https://wfsim.app/weapons/Velox), [벨록스 프라임](https://wfsim.app/weapons/Velox_Prime), [보어](https://wfsim.app/weapons/Boar), [보어 프라임](https://wfsim.app/weapons/Boar_Prime), [본다르](https://wfsim.app/weapons/Vondar), [볼터](https://wfsim.app/weapons/Boltor), [볼터 프라임](https://wfsim.app/weapons/Boltor_Prime), [불클락](https://wfsim.app/weapons/Vulklok), [뷰보니코](https://wfsim.app/weapons/Bubonico), [브락](https://wfsim.app/weapons/Brakk), [브래튼](https://wfsim.app/weapons/Braton), [브래튼 반달](https://wfsim.app/weapons/Braton_Vandal), [브래튼 프라임](https://wfsim.app/weapons/Braton_Prime), [브롱코](https://wfsim.app/weapons/Bronco), [브롱코 프라임](https://wfsim.app/weapons/Bronco_Prime), [빈퀴부스](https://wfsim.app/weapons/vinquibus), [사게크 프라임](https://wfsim.app/weapons/Sagek_Prime), [사이아넥스](https://wfsim.app/weapons/Cyanex), [사이크론](https://wfsim.app/weapons/Cycron), [생티 티그리스](https://wfsim.app/weapons/Sancti_Tigris), [세도](https://wfsim.app/weapons/Cedo), [세도 프라임](https://wfsim.app/weapons/Cedo_Prime), [세두](https://wfsim.app/weapons/Shedu), [세스트라](https://wfsim.app/weapons/Cestra), [세큐라 듀얼 세스트라](https://wfsim.app/weapons/Secura_Dual_Cestra), [소니코어](https://wfsim.app/weapons/Sonicor), [소마](https://wfsim.app/weapons/Soma), [소마 프라임](https://wfsim.app/weapons/Soma_Prime), [소벡](https://wfsim.app/weapons/Sobek), [수프라](https://wfsim.app/weapons/Supra), [수프라 반달](https://wfsim.app/weapons/Supra_Vandal), [스위퍼](https://wfsim.app/weapons/Sweeper), [스위퍼 프라임](https://wfsim.app/weapons/Sweeper_Prime), [스터바](https://wfsim.app/weapons/Stubba), [스트라다바](https://wfsim.app/weapons/Stradavar), [스트라다바 프라임](https://wfsim.app/weapons/Stradavar_Prime), [스트런](https://wfsim.app/weapons/Strun), [스트런 레이스](https://wfsim.app/weapons/Strun_Wraith), [스트런 프라임](https://wfsim.app/weapons/Strun_Prime), [스팅어](https://wfsim.app/weapons/Stinger), [스포로트릭스](https://wfsim.app/weapons/Sporothrix), [시냅스](https://wfsim.app/weapons/Synapse), [아르고나크](https://wfsim.app/weapons/Argonak), [아르뷰셉](https://wfsim.app/weapons/Arbucep), [아르탁스](https://wfsim.app/weapons/Artax), [아스틸라](https://wfsim.app/weapons/Astilla), [아스틸라 프라임](https://wfsim.app/weapons/Astilla_Prime), [아이올락](https://wfsim.app/weapons/Aeolak), [아지마](https://wfsim.app/weapons/Azima), [아크브롱코](https://wfsim.app/weapons/Akbronco), [아크브롱코 프라임](https://wfsim.app/weapons/Akbronco_Prime), [아크소마티](https://wfsim.app/weapons/Aksomati), [아크소마티 프라임](https://wfsim.app/weapons/Aksomati_Prime), [아크스틸레토](https://wfsim.app/weapons/Akstiletto), [아크스틸레토 프라임](https://wfsim.app/weapons/Akstiletto_Prime), [아크자가라](https://wfsim.app/weapons/Akjagara), [아크자가라 프라임](https://wfsim.app/weapons/Akjagara_Prime), [아크자니](https://wfsim.app/weapons/Akzani), [아퓨리스](https://wfsim.app/weapons/Afuris), [아퓨리스 프라임](https://wfsim.app/weapons/Afuris_Prime), [알터녹스](https://wfsim.app/weapons/Alternox), [알터녹스 프라임](https://wfsim.app/weapons/Alternox_Prime), [에피타프](https://wfsim.app/weapons/Epitaph), [에피타프 프라임](https://wfsim.app/weapons/Epitaph_Prime), [엔카우스](https://wfsim.app/weapons/Enkaus), [오큐코어](https://wfsim.app/weapons/Ocucor), [유포나 프라임](https://wfsim.app/weapons/Euphona_Prime), [임페라토르](https://wfsim.app/weapons/Imperator), [임페라토르 반달](https://wfsim.app/weapons/Imperator_Vandal), [자르](https://wfsim.app/weapons/Zarr), [자이모스](https://wfsim.app/weapons/Zymos), [제갈](https://wfsim.app/weapons/Zhuge), [제갈 프라임](https://wfsim.app/weapons/Zhuge_Prime), [제니스](https://wfsim.app/weapons/Zenith), [카락](https://wfsim.app/weapons/Karak), [카락 레이스](https://wfsim.app/weapons/Karak_Wraith), [컨벡트릭스](https://wfsim.app/weapons/Convectrix), [코다 바소시스트](https://wfsim.app/weapons/Coda_Bassocyst), [코다 뷰보니코](https://wfsim.app/weapons/Coda_Bubonico), [코다 스포로트릭스](https://wfsim.app/weapons/Coda_Sporothrix), [코다 시냅스](https://wfsim.app/weapons/Coda_Synapse), [코다 헤마](https://wfsim.app/weapons/Coda_Hema), [코르바스](https://wfsim.app/weapons/Corvas), [코르바스 프라임](https://wfsim.app/weapons/Corvas_Prime), [코르테지](https://wfsim.app/weapons/Cortege), [코린트](https://wfsim.app/weapons/Corinth), [코린트 프라임](https://wfsim.app/weapons/Corinth_Prime), [코막](https://wfsim.app/weapons/Kohmak), [코모렉스](https://wfsim.app/weapons/Komorex), [콤](https://wfsim.app/weapons/Kohm), [콰츠](https://wfsim.app/weapons/Quatz), [콴타](https://wfsim.app/weapons/Quanta), [콴타 반달](https://wfsim.app/weapons/Quanta_Vandal), [쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler), [쿠바 드락군](https://wfsim.app/weapons/Kuva_Drakgoon), [쿠바 브락](https://wfsim.app/weapons/Kuva_Brakk), [쿠바 브람마](https://wfsim.app/weapons/Kuva_Bramma), [쿠바 소벡](https://wfsim.app/weapons/Kuva_Sobek), [쿠바 아얀가](https://wfsim.app/weapons/Kuva_Ayanga), [쿠바 자르](https://wfsim.app/weapons/Kuva_Zarr), [쿠바 차쿠르](https://wfsim.app/weapons/Kuva_Chakkhurr), [쿠바 카락](https://wfsim.app/weapons/Kuva_Karak), [쿠바 콤](https://wfsim.app/weapons/Kuva_Kohm), [쿠바 쿼르탁](https://wfsim.app/weapons/Kuva_Quartakk), [쿠바 트윈 스터바](https://wfsim.app/weapons/Kuva_Twin_Stubbas), [쿠바 하인드](https://wfsim.app/weapons/Kuva_Hind), [쿠바 헥](https://wfsim.app/weapons/Kuva_Hek), [쿼르탁](https://wfsim.app/weapons/Quartakk), [크라이오트라](https://wfsim.app/weapons/Cryotra), [타지코어](https://wfsim.app/weapons/Tazicor), [테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion), [테넷 데트론](https://wfsim.app/weapons/Tenet_Detron), [테넷 디플로스](https://wfsim.app/weapons/Tenet_Diplos), [테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron), [테넷 스파이렉스](https://wfsim.app/weapons/Tenet_Spirex), [테넷 콴타](https://wfsim.app/weapons/Tenet_Quanta), [테넷 테트라](https://wfsim.app/weapons/Tenet_Tetra), [테넷 플럭스 라이플](https://wfsim.app/weapons/Tenet_Flux_Rifle), [테노라](https://wfsim.app/weapons/Tenora), [테노라 프라임](https://wfsim.app/weapons/Tenora_Prime), [테트라](https://wfsim.app/weapons/Tetra), [텔로스 볼터](https://wfsim.app/weapons/Telos_Boltor), [토리드](https://wfsim.app/weapons/Torid), [트럼나](https://wfsim.app/weapons/Trumna), [트럼나 프라임](https://wfsim.app/weapons/Trumna_Prime), [트윈 그라카타](https://wfsim.app/weapons/Twin_Grakatas), [트윈 그렘린즈](https://wfsim.app/weapons/Twin_Gremlins), [트윈 로가](https://wfsim.app/weapons/Twin_Rogga), [트윈 바이퍼즈](https://wfsim.app/weapons/Twin_Vipers), [트윈 바이퍼즈 레이스](https://wfsim.app/weapons/Twin_Vipers_Wraith), [트윈 코막](https://wfsim.app/weapons/Twin_Kohmak), [티그리스](https://wfsim.app/weapons/Tigris), [티그리스 프라임](https://wfsim.app/weapons/Tigris_Prime), [파라시스트](https://wfsim.app/weapons/Paracyst), [파이드라](https://wfsim.app/weapons/Phaedra), [파이라나](https://wfsim.app/weapons/Pyrana), [파이라나 프라임](https://wfsim.app/weapons/Pyrana_Prime), [판타즈마](https://wfsim.app/weapons/Phantasma), [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime), [팬서라](https://wfsim.app/weapons/Panthera), [팬서라 프라임](https://wfsim.app/weapons/Panthera_Prime), [펄민](https://wfsim.app/weapons/Fulmin), [펄민 프라임](https://wfsim.app/weapons/Fulmin_Prime), [페이지](https://wfsim.app/weapons/Phage), [펠락스](https://wfsim.app/weapons/Felarx), [퓨리스](https://wfsim.app/weapons/Furis), [프라임 레이저 라이플](https://wfsim.app/weapons/Prime_Laser_Rifle), [프리즈마 고르곤](https://wfsim.app/weapons/Prisma_Gorgon), [프리즈마 그라카타](https://wfsim.app/weapons/Prisma_Grakata), [프리즈마 듀얼 데큐리온](https://wfsim.app/weapons/Prisma_Dual_Decurions), [프리즈마 버스트 레이저](https://wfsim.app/weapons/Prisma_Burst_Laser), [프리즈마 테트라](https://wfsim.app/weapons/Prisma_Tetra), [프리즈마 트윈 그렘린즈](https://wfsim.app/weapons/Prisma_Twin_Gremlins), [플럭스 라이플](https://wfsim.app/weapons/Flux_Rifle), [플럭투스](https://wfsim.app/weapons/Fluctus), [하르팍](https://wfsim.app/weapons/Harpak), [하인드](https://wfsim.app/weapons/Hind), [헤마](https://wfsim.app/weapons/Hema), [헥](https://wfsim.app/weapons/Hek), [헬스트럼](https://wfsim.app/weapons/Helstrum), [히가사](https://wfsim.app/weapons/Higasa), [히스트릭스](https://wfsim.app/weapons/Hystrix), [히스트릭스 프라임](https://wfsim.app/weapons/Hystrix_Prime)

### W = 0.4 (Humanoid net 1.43× · 6 non-melee)

[벡티스](https://wfsim.app/weapons/Vectis), [벡티스 프라임](https://wfsim.app/weapons/Vectis_Prime), [불카](https://wfsim.app/weapons/Vulkar), [불카 레이스](https://wfsim.app/weapons/Vulkar_Wraith), [스나이프트론](https://wfsim.app/weapons/Snipetron), [스나이프트론 반달](https://wfsim.app/weapons/Snipetron_Vandal)

### W = 0.5 (Humanoid net 1.33× · 89 non-melee)

[EFV-8 마스](https://wfsim.app/weapons/EFV-8_Mars), [MK1 쿠나이](https://wfsim.app/weapons/MK1-Kunai), [그리모어](https://wfsim.app/weapons/Grimoire), [그린락](https://wfsim.app/weapons/Grinlok), [넬](https://wfsim.app/weapons/Knell), [넬 프라임](https://wfsim.app/weapons/Knell_Prime), [덱스 시바리스](https://wfsim.app/weapons/Dex_Sybaris), [디스페어](https://wfsim.app/weapons/Despair), [라이엇-848](https://wfsim.app/weapons/Riot-848), [라토](https://wfsim.app/weapons/Lato), [라토 반달](https://wfsim.app/weapons/Lato_Vandal), [라토 프라임](https://wfsim.app/weapons/Lato_Prime), [락타 발리스티카](https://wfsim.app/weapons/Rakta_Ballistica), [래트론](https://wfsim.app/weapons/Latron), [래트론 레이스](https://wfsim.app/weapons/Latron_Wraith), [래트론 프라임](https://wfsim.app/weapons/Latron_Prime), [레이텀](https://wfsim.app/weapons/Laetum), [렉스](https://wfsim.app/weapons/Lex), [렉스 프라임](https://wfsim.app/weapons/Lex_Prime), [렌즈](https://wfsim.app/weapons/Lenz), [매그너스](https://wfsim.app/weapons/Magnus), [매그너스 프라임](https://wfsim.app/weapons/Magnus_Prime), [머솔론](https://wfsim.app/weapons/Mausolon), [메어락](https://wfsim.app/weapons/Marelok), [바스토](https://wfsim.app/weapons/Vasto), [바스토 프라임](https://wfsim.app/weapons/Vasto_Prime), [발리스티카](https://wfsim.app/weapons/Ballistica), [발리스티카 프라임](https://wfsim.app/weapons/Ballistica_Prime), [버스튼](https://wfsim.app/weapons/Burston), [버스튼 프라임](https://wfsim.app/weapons/Burston_Prime), [베르트](https://wfsim.app/weapons/Veldt), [베이코어 메어락](https://wfsim.app/weapons/Vaykor_Marelok), [볼토](https://wfsim.app/weapons/Bolto), [세펄크럼](https://wfsim.app/weapons/Sepulcrum), [스테플로스](https://wfsim.app/weapons/Steflos), [스테플로스 프라임](https://wfsim.app/weapons/Steflos_Prime), [스피라](https://wfsim.app/weapons/Spira), [스피라 프라임](https://wfsim.app/weapons/Spira_Prime), [시바리스](https://wfsim.app/weapons/Sybaris), [시바리스 프라임](https://wfsim.app/weapons/Sybaris_Prime), [시카루스](https://wfsim.app/weapons/Sicarus), [시카루스 프라임](https://wfsim.app/weapons/Sicarus_Prime), [싱가스](https://wfsim.app/weapons/Cyngas), [쏜바크](https://wfsim.app/weapons/Thornbak), [아르카 시스코](https://wfsim.app/weapons/Arca_Scisco), [아쏘다이](https://wfsim.app/weapons/Athodai), [아쏘다이 프라임](https://wfsim.app/weapons/Athodai_Prime), [아크리드](https://wfsim.app/weapons/Acrid), [아크매그너스](https://wfsim.app/weapons/Akmagnus), [아크매그너스 프라임](https://wfsim.app/weapons/Akmagnus_Prime), [아크바스토](https://wfsim.app/weapons/Akvasto), [아크바스토 프라임](https://wfsim.app/weapons/Akvasto_Prime), [아크볼토](https://wfsim.app/weapons/Akbolto), [아크볼토 프라임](https://wfsim.app/weapons/Akbolto_Prime), [아크손돌](https://wfsim.app/weapons/Aksondol), [아클라토](https://wfsim.app/weapons/Aklato), [아클렉스](https://wfsim.app/weapons/Aklex), [아클렉스 프라임](https://wfsim.app/weapons/Aklex_Prime), [아티카](https://wfsim.app/weapons/Attica), [앰배서더](https://wfsim.app/weapons/Ambassador), [오노스](https://wfsim.app/weapons/Onos), [자일락](https://wfsim.app/weapons/Zylok), [자일락 프라임](https://wfsim.app/weapons/Zylok_Prime), [자크티](https://wfsim.app/weapons/Zakti), [자크티 프라임](https://wfsim.app/weapons/Zakti_Prime), [카타볼리스트](https://wfsim.app/weapons/Catabolyst), [코다 카타볼리스트](https://wfsim.app/weapons/Coda_Catabolyst), [코다 타이시스](https://wfsim.app/weapons/Coda_Tysis), [쿠나이](https://wfsim.app/weapons/Kunai), [쿠바 크라켄](https://wfsim.app/weapons/Kuva_Kraken), [퀠러](https://wfsim.app/weapons/Quellor), [크라켄](https://wfsim.app/weapons/Kraken), [타이시스](https://wfsim.app/weapons/Tysis), [테넷 페록스](https://wfsim.app/weapons/Tenet_Ferrox), [테넷 플링크스](https://wfsim.app/weapons/Tenet_Plinx), [텔로스 아크볼토](https://wfsim.app/weapons/Telos_Akbolto), [티버론](https://wfsim.app/weapons/Tiberon), [티버론 프라임](https://wfsim.app/weapons/Tiberon_Prime), [판데로](https://wfsim.app/weapons/Pandero), [판데로 프라임](https://wfsim.app/weapons/Pandero_Prime), [페록스](https://wfsim.app/weapons/Ferrox), [펜모어](https://wfsim.app/weapons/Phenmor), [푸실라이](https://wfsim.app/weapons/Fusilai), [프리즈마 그린락](https://wfsim.app/weapons/Prisma_Grinlok), [프리즈마 렌즈](https://wfsim.app/weapons/Prisma_Lenz), [플링크스](https://wfsim.app/weapons/Plinx), [하알부](https://wfsim.app/weapons/Haalvu), [히코우](https://wfsim.app/weapons/Hikou), [히코우 프라임](https://wfsim.app/weapons/Hikou_Prime)

### W = 1.0 (Humanoid net 1.00× · 27 non-melee)

[MK1 패리스](https://wfsim.app/weapons/MK1-Paris), [눈차사](https://wfsim.app/weapons/Nunchasa), [다이큐](https://wfsim.app/weapons/Daikyu), [다이큐 프라임](https://wfsim.app/weapons/Daikyu_Prime), [드레드](https://wfsim.app/weapons/Dread), [락타 세르노스](https://wfsim.app/weapons/Rakta_Cernos), [란카](https://wfsim.app/weapons/Lanka), [루비코](https://wfsim.app/weapons/Rubico), [루비코 프라임](https://wfsim.app/weapons/Rubico_Prime), [마이터](https://wfsim.app/weapons/Miter), [뮤탈리스트 세르노스](https://wfsim.app/weapons/Mutalist_Cernos), [불칵스](https://wfsim.app/weapons/Vulcax), [세르노스](https://wfsim.app/weapons/Cernos), [세르노스 프라임](https://wfsim.app/weapons/Cernos_Prime), [신타](https://wfsim.app/weapons/Cinta), [아카리우스](https://wfsim.app/weapons/Akarius), [아카리우스 프라임](https://wfsim.app/weapons/Akarius_Prime), [액셀트라](https://wfsim.app/weapons/Acceltra), [액셀트라 프라임](https://wfsim.app/weapons/Acceltra_Prime), [옵티코어](https://wfsim.app/weapons/Opticor), [옵티코어 반달](https://wfsim.app/weapons/Opticor_Vandal), [이븐송](https://wfsim.app/weapons/Evensong), [패리스](https://wfsim.app/weapons/Paris), [패리스 프라임](https://wfsim.app/weapons/Paris_Prime), [페리게일](https://wfsim.app/weapons/Perigale), [페리게일 프라임](https://wfsim.app/weapons/Perigale_Prime), [프로보시스 세르노스](https://wfsim.app/weapons/Proboscis_Cernos)

### W = 1.5 (Humanoid net 0.80× · 1 non-melee)

[뉴트럴라이저](https://wfsim.app/weapons/Neutralizer)

