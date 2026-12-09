> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/ko/mechanics/beam-weapons | Simulator: https://wfsim.app/ko/mechanics/beam-weapons#beam-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/beam-weapons | Reuse: https://wfsim.app/ko/reuse

# 빔 무기 (지속형 무기)

- **발사 방식**: `Held` (지속) — `1 ÷ 연사력`초마다 피해 틱 1회 판정
- **탄약 소모**: 기본 **틱당 0.5발** · 인카논 충전 게이지 및 일부 빔 무기는 **틱당 1.0발**
- **예열 곡선**: 무기 하한치(기본 **20%**)에서 시작, **0.6초**간 상승, 사격 중단 시 **0.8초** 유지 후 **1.2초**간 감쇠
- **멀티샷 규칙**: 모든 빔이 **단일 틱**으로 병합: 직격 `× M`, 상태 이상 `× M`, 치명타 **1회** → **지속 피해(DoT)는 `M²` 비례**
- **두께 꿰뚫기**: 말단 피해 구체(`radius > 0`)가 존재하면 두께 꿰뚫기 깊이를 **0**으로 강제 고정
- **헤드샷**: 주 빔 직격 및 두께 꿰뚫기 타격만 가능(구체·연쇄·촉수는 몸통 고정)


> [!TLDR] 한눈에 보기 — 빔 무기 모딩을 바꾸는 5가지 법칙
> * **멀티샷은 지속 피해(DoT)를 제곱(`M²`)으로 키웁니다**: 추가 멀티샷 빔이 단일 틱으로 병합되면서 상태 이상 발동 빈도(`× M`)와 중첩당 기본 피해(`× M`)를 동시에 곱합니다. 화염·독성·전기·가스·베기 기준 **3× 멀티샷은 DoT DPS를 9배**로 끌어올립니다(일반 소총의 3배).
> * **첫 번째 틱은 20% 고정이 아닙니다**: 1틱이 발사되기 *전에* 예열 타이머가 `1 ÷ 연사력`초만큼 먼저 진행되므로, 연사력이 높을수록 1틱이 더 일찍 적중해 단일 틱 비율(%)이 낮아집니다. 예열 도중 부여된 모든 DoT 중첩은 그 낮은 배율을 영구적으로 스냅샷합니다.
> * **짧은 재장전은 예열을 전혀 잃지 않습니다**: 사격을 멈춰도 적마다 **0.8초** 동안 100% 예열이 유지됩니다. **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**(재장전 0.5초)은 100%를 유지하고, **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**(재장전 2.0초)은 완전히 초기화됩니다.
> * **말단 구체 빔에는 두께 꿰뚫기가 무효입니다**: **[토리드](https://wfsim.app/weapons/Torid)(인카논)**, **[이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)**, **[카타볼리스트](https://wfsim.app/weapons/Catabolyst)**처럼 말단 피해 반경(`radius > 0`)이 있는 빔은 두께 꿰뚫기가 **0**으로 강제 고정됩니다. 두께 꿰뚫기 모드는 `radius == 0`인 연쇄 빔(**[앰프렉스](https://wfsim.app/weapons/Amprex)**, **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**, **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**, **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)**, **[라크스퍼](https://wfsim.app/weapons/Larkspur)**)에 장착하세요.
> * **빔 사거리 ≠ 연쇄 거리**: **시니스터 리치** / **루이너스 익스텐션**은 주 빔(및 **[오큐코어](https://wfsim.app/weapons/Ocucor)** 촉수) 길이만 늘리고, **파이어스톰**은 말단 구체 반경만 키웁니다. 어느 쪽도 연쇄 점프 거리는 늘리지 못합니다.

## 핵심 공식

| 메커니즘 | 공식 / 상수 | 적용 범위 및 예외 |
| --- | --- | --- |
| **틱 속도 및 탄약** | `초당 틱 수 = 연사력` · `틱당 0.5발` | 모든 인카논 게이지, 기본 **[이그니스](https://wfsim.app/weapons/Ignis)**, **[아토모스](https://wfsim.app/weapons/Atomos)**, 기본 **[뉴코어](https://wfsim.app/weapons/Nukor)**, **[베르글라](https://wfsim.app/weapons/Verglas)**, **[바스무](https://wfsim.app/weapons/Basmu)** / **[아쏘다이](https://wfsim.app/weapons/Athodai)** 보조 발사는 `틱당 1.0발` |
| **`k`번째 틱 예열 배율** | `R(k) = Floor + (1 - Floor) × min(1, k ÷ (FR × T_rise))` | 기본 `Floor = 0.20`, `T_rise = 0.6 s`; `Floor = 1.0`은 예열 생략(**[퓨리스](https://wfsim.app/weapons/Furis) 인카논**, **[버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary) 보조무기**, **[오노스](https://wfsim.app/weapons/Onos) 인카논**) |
| **유지 및 감쇠** | 유휴 후 `0.8 s` 유지 → `1.2 s` 동안 `0`까지 선형 감쇠(총 `2.0 s`) | 적마다 독립 타이머 적용; 감쇠 도중 재사격 시 웜 리스타트 발동 |
| **병합 멀티샷** | 직격 `× M` · 상태 이상 `× M` · 치명타 `1×` → **DoT `× M²`** | **[판타즈마](https://wfsim.app/weapons/Phantasma)** / **[페이지](https://wfsim.app/weapons/Phage)**는 외곽 빔만 적용: `1 + (B - 1) × (1 + MS)` |
| **두께 꿰뚫기 제한** | `radius > 0` ⇒ 두께 꿰뚫기 깊이를 `0`으로 강제 고정 | 무한 신체 관통(**[이그니스](https://wfsim.app/weapons/Ignis)**, **[판타즈마](https://wfsim.app/weapons/Phantasma)**, **[코르테지](https://wfsim.app/weapons/Cortege)**, **[오노스](https://wfsim.app/weapons/Onos)**, **[아쏘다이](https://wfsim.app/weapons/Athodai) 보조 발사**)은 별도 플래그 |

---

## 1. 빔 틱의 작동 원리

**빔 무기**(`Held` 지속 발사 방식)는 개별 탄환을 발사하지 않습니다. 발사 키를 누르고 있는 동안 `1 ÷ 연사력`초마다 피해 틱 1회를 판정하며, 같은 대상에 적중한 모든 멀티샷 빔을 단일 틱으로 병합해 계산합니다.

```text
Hold Trigger (1 tick every 1/FR s)
  -> Advance target ramp clock (+1/FR s), roll integer multishot M
  -> Merge M beams into 1 tick:
       * Direct damage  x M x Ramp
       * Status chance  x M  (can proc >1 stack/tick)
       * Crit chance    x 1  (single crit roll for the tick)
       * DoT base       x M x Ramp  --> Expected DoT scales as M^2
```

### 연사력 및 탄약 효율

* **초당 틱 수**는 모딩된 **연사력**과 같습니다.
* **탄창당 틱 수** = `탄창 용량 ÷ 틱당 탄약 소모`(대부분의 빔은 `0.5`, 예외 무기는 `1.0`).
* **파생 타격은 탄약을 소모하지 않습니다**: 연쇄, 말단 구체, 자동 조준 보조 빔은 **추가 탄약을 0발** 소모합니다.
* **틱당 1.0발 예외 무기**: 기본 **[이그니스](https://wfsim.app/weapons/Ignis)**(**[이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)**는 `0.5`), **[아토모스](https://wfsim.app/weapons/Atomos)**, 기본 **[뉴코어](https://wfsim.app/weapons/Nukor)**, **[바스무](https://wfsim.app/weapons/Basmu)**(보조 발사), **[아쏘다이](https://wfsim.app/weapons/Athodai) / [아쏘다이 프라임](https://wfsim.app/weapons/Athodai_Prime)**(보조 발사), 센티넬 무기 **[베르글라](https://wfsim.app/weapons/Verglas) / [베르글라 프라임](https://wfsim.app/weapons/Verglas_Prime)**, 그리고 **모든 인카논 빔 충전 게이지**.

#### 계산 예시: 탄창 및 인카논 충전 지속시간

* **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**(`틱당 0.5발`): 탄창 `90` ÷ `0.5` = `180`틱 ÷ 연사력 `12` = **`15.0초`** 연속 사격.
* **[베르글라 프라임](https://wfsim.app/weapons/Verglas_Prime)**(`틱당 1.0발`): 탄창 `80` ÷ 연사력 `12` = **`6.67초`**(`13.33초`가 아님).
* **[토리드](https://wfsim.app/weapons/Torid)(인카논)**(`틱당 1.0 충전`): 충전량 `170` ÷ 연사력 `8` = **`21.25초`**. 인카논 충전 게이지는 탄창 용량과 탄약 효율을 무시합니다(예: 프라이머리 크럭스의 탄약 효율 효과는 미적용, 상태 이상 확률 보너스는 정상 적용).


### 병합 멀티샷과 제곱(`M²`) 상태 이상 DoT

일반 소총에서 멀티샷 `3.0`은 탄환 3발을 따로 발사해 치명타와 상태 이상을 각각 굴립니다. 반면 빔 무기가 단일 대상을 맞히면 굴려진 정수 멀티샷 `M`(예: `2.8`이면 20% 확률로 `M = 2`, 80% 확률로 `M = 3`)이 **단일 틱으로 병합**됩니다:

| 대상에 적용되는 항목 | 일반 소총(`M`발) | 빔 무기(병합된 1틱) |
| --- | :---: | :---: |
| **직접 피해** | `M`회 타격 × `1×` 피해 = **`M×`** | `1`회 타격 × `M×` 피해 = **`M×`** |
| **발사당 상태 이상 횟수** | `M`회 판정 × `SC` = **`M×`** | `1`틱 × `(M × SC)` = **`M×`** (`>100%` 다중 발동) |
| **DoT 중첩당 기본 피해** | 단일 탄환 기본 피해 `1×` | **병합 기본 피해 `M×`** |
| **기대 DoT DPS(화염/독성/전기/가스/베기)** | **`M×`** | **`M²`** (`×M` 발동 횟수 × `×M` 기본 피해) |
| **치명타 판정** | `M`회 독립 판정 | 틱 전체에 **1회 판정**(기댓값 동일, 분산 증가) |

**반드시 알아야 할 멀티샷 예외 2가지:**
1. **중심 빔 산탄총(**[판타즈마](https://wfsim.app/weapons/Phantasma) / [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**, **[페이지](https://wfsim.app/weapons/Phage)**)**: 멀티샷은 **외곽 빔에만 적용**되며 중심 빔 1개는 고정됩니다:
   ```text
   실제 빔 수 = (기본 빔 수 - 1) × (1 + 멀티샷 보너스) + 1
   ```
2. **구체 외곽 타격은 멀티샷을 무시합니다**: 주 빔 직격, 두께 꿰뚫기 타격, 직격에서 뻗은 연쇄, **[보어](https://wfsim.app/weapons/Boar) 인카논** 자동 조준 빔과 연쇄, **[오큐코어](https://wfsim.app/weapons/Ocucor)** 촉수는 모두 멀티샷의 영향을 받습니다. 반면 말단 **피해 구체(`radius > 0`)**에 간접 피격된 대상과 그 대상에서 파생된 연쇄는 멀티샷이 적용되지 않습니다(`1×` 고정).

> [!BUILD]
> 멀티샷은 DoT 빔 무기에서 상태 이상 DPS를 제곱(`M²`)으로 끌어올리는 최고 효율 능력치입니다. **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**조차 멀티샷 `+120%`를 장착하면 빔 수가 `6`개에서 `12`개(`2×`)로 늘어, 최대 예열 시 화염 DPS가 **4배(`4×`)**로 뜁니다.

#### 계산 증명: M² 화염 스케일링, 헌터 뮤니션즈 및 중심 빔 수학

**1. 소총 vs. 빔 화염 DoT(기본 피해 `100`, 화염 `+100%`, 상태 이상 `30%`, `M = 3`)**
* **소총**: `3 × 30% = 0.9`회 발동 × 틱당 `100`(`100 × 0.5 × 2.0`) = 기대 화염 틱 **`90`**(`3×`).
* **빔**: 병합 상태 이상 `90%`(`0.9`회 발동) × 틱당 `300`(`300 × 0.5 × 2.0`) = 기대 화염 틱 **`270`**(**`9×` — 소총의 3배**).

**2. 강제 발동 모드(헌터 뮤니션즈, 인터널 블리딩) — 치명타 100%, `M = 3`, 베기 `30%`**
* **소총**: `3`회 판정 × `30%` = `0.9`중첩 × 기본 `100` = **`90`**.
* **빔**: 병합 `1`회 판정 × `30%` = `0.3`중첩 × 병합 기본 `300` = **`90`**.
* 기대 DPS는 **완전히 동일**하며, 빔은 발동 횟수가 적은 대신 3배 강한 베기 중첩을 만듭니다.

**3. 중심 빔 제외 외곽 전용 계산 — 멀티샷 `+120%`(`2.2×`)**
* **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**(외곽 5 + 중심 1): `5 × 2.2 + 1 =` **`12.0`개 빔**(`13.2`가 아님).
* **[페이지](https://wfsim.app/weapons/Phage)**(외곽 6 + 중심 1): `6 × 2.2 + 1 =` **`14.2`개 빔**(`15.4`가 아님).


### 단일 틱 직격 및 DoT 정확 공식

```text
Direct Tick = Single-Beam Modded Damage × M × Ramp × Crit × Part × Faction × Final × Armor/Res

DoT Tick    = Single-Beam Base Damage × M × Ramp × Crit × Part × Faction
            × StatusCoeff × (1 + MatchingElement%) × Faction × (1 + StatusDamage%)
```

| 항 | 의미 |
| --- | --- |
| `Single-Beam Base Damage` | 무기 기본 피해 × 기본 피해 모드만 적용(속성 모드 제외) |
| `M` | 해당 틱에 굴려진 정수 멀티샷 |
| `Ramp` | 대상의 현재 예열 배율(`Floor`~`1.0`), 모든 DoT 중첩에 **영구 스냅샷** |
| `Crit` | `1 + CritTier × (CritDamage - 1)` (헤드샷 치명타는 치명타 피해 2배: `1 + k × (2×CD - 1)`) |
| `StatusCoeff` | 베기 `0.35` · 화염, 독성, 전기, 가스 `0.50` (베기는 `MatchingElement% = 0`) |
| `Faction` | `1 + FactionMod + Roar` — DoT 틱에 **두 번(`F²`)** 곱해짐 |

---

## 2. 피해 예열(Ramp-Up) 수명 주기

빔 예열은 단순한 "20% → 100%" 게이지가 아닙니다. **모든 적마다 독립적으로 추적되는 5단계 상태 머신**입니다:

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


### 1단계: 첫 번째 틱이 연사력에 따라 변하는 이유(선행 진행)

빔이 새 대상에 닿으면 첫 틱까지 `1 ÷ 연사력`초를 대기하며, 엔진은 **1틱을 판정하기 전에 예열 타이머를 `1 ÷ 연사력`초만큼 먼저 진행**시킵니다:

```text
Tick k Ramp Progress   = min(1, k ÷ (Fire Rate × T_rise))
Tick k Ramp Multiplier = Floor + (1 - Floor) × min(1, k ÷ (Fire Rate × T_rise))
```

연사력을 높였을 때 1틱의 *비율(%)*이 낮아지는 이유는 단지 1틱이 더 빨리 적중하기 때문입니다(`0.066초` vs `0.156초`). 전체 `0.6초` 예열 구간을 합산하면 연사력이 높을수록 더 많은 틱이 들어가 총피해는 오히려 커집니다.

#### 계산 예시: 토리드 인카논과 판타즈마 프라임의 첫 번째 틱

**[토리드](https://wfsim.app/weapons/Torid)(인카논)**(`Floor = 20%`, `T_rise = 0.6 s`):
* **연사력 `6.4`**(간격 `0.156 s`): 진행도 `1 ÷ (6.4 × 0.6) = 26.04%` → 1틱 = **`40.8%`**.
* **연사력 `8.0`**(기본, `0.125 s`): 1틱 **`36.7%`** → 2틱 **`53.3%`** → 3틱 **`70.0%`** → 4틱 **`86.7%`** → 5틱(`0.625 s`) **`100.0%`**.
* **연사력 `15.2`**(연사력 `+90%`, `0.066 s`): 진행도 `1 ÷ (15.2 × 0.6) = 10.96%` → 1틱 = **`28.8%`**(0.658초 시점 10틱에서 100% 도달).

**[판타즈마](https://wfsim.app/weapons/Phantasma) / [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**(`Floor = 2%`, `T_rise = 0.6 s`):
* 기본 **연사력 `12`**: `1 ÷ 7.2 = 13.89%` → 1틱 = `2% + 98% × 13.89% =` **`15.61%`**(흔히 알려진 "약 15% 첫 틱"의 실제 원인).
* 모딩 **연사력 `24`**: `1 ÷ 14.4 = 6.94%` → 1틱 = **`8.81%`**.


### 2단계: 상태 이상 DoT 스냅샷

예열 중에 부여된 화염·독성·전기·가스·베기 상태 이상은 **해당 틱의 예열 배율을 기본 피해에 영구적으로 고정**합니다. 나중에 예열이 100%에 도달해도 이전 중첩의 피해는 올라가지 않습니다.

#### 계산 예시: 예열 구간 동안 화염을 중첩하는 판타즈마 프라임

기본 연사력 `12`, 하한 `2%`, 총 기본 피해 `90`, 화염 `+90%`:
* 1틱(`0.083 s`, **`15.6%`**) → 중첩 기본값 `14.05`
* 2틱(`0.167 s`, **`29.2%`**) → 중첩 기본값 `26.30`
* 4틱(`0.333 s`, **`56.4%`**) → 중첩 기본값 `50.80`
* 7틱(`0.583 s`, **`97.3%`**) → 중첩 기본값 `87.55`
* 8틱 이상(`0.667 s`, **`100.0%`**) → 중첩 기본값 `90.00`

결과: 냉각 상태에서 쌓은 첫 10중첩 화염의 합산 틱은 **`669–690`**(최대 예열 시 `855`보다 크게 낮음)인 반면, 100% 예열 상태에서 쌓은 *다음* 10중첩은 온전한 **`+855`**를 더해줍니다(`687 → 1,542`).


### 3·4단계: 유예 유지, 감쇠 및 웜 리스타트

재장전, 회피, 조준 전환 등으로 사격이 멈추면 대상의 타이머가 **유휴 간격(`idle`)**을 확인합니다:

```text
idle = Current Hit Time - Last Hit Time - (1 ÷ Fire Rate)

If idle ≤ Grace Delay (default 0.8 s):
    progress unchanged  → 100% preserved (zero decay)

If idle > Grace Delay:
    decay_duration = T_rise × Decay Divisor  (default 0.6 × 2 = 1.2 s; 2.0 s total with delay)
    progress = max(0, prev_progress - (idle - Grace Delay) ÷ decay_duration)
```

감쇠 도중에 사격을 재개하면 남은 진행도에서(선행 진행 `1 ÷ FR` 1회 포함) **웜 리스타트**가 발동합니다:
* **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)(재장전 `0.5 s`)**: `idle ≈ 0.5 s ≤ 0.8 s` → **손실 없이 100% 예열 유지**.
* **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)(재장전 `2.0 s`)**: `idle ≈ 2.0 s`가 유예 `0.8 s`와 감쇠 `1.2 s`를 모두 소진 → 완전 초기화되어 **`31.1%`**부터 다시 시작.

### 5단계: 다수 적 교전 시 대상별 독립 타이머

1. **적마다 독립 타이머 1개**: 모든 적은 각자의 예열 타이머를 갖습니다(예외적으로 **[타지코어](https://wfsim.app/weapons/Tazicor)**와 **[팬서라](https://wfsim.app/weapons/Panthera) 보조 발사**만 빔 전체가 하나의 타이머를 공유).
2. **모든 타격 판정이 해당 적의 타이머를 공유**: 주 빔, 말단 구체, 두께 꿰뚫기, 연쇄가 모두 적 X의 같은 타이머를 진행시킵니다.
3. **동시 다중 연쇄도 타이머는 1회만 진행**: 같은 틱에 연쇄 기점 3개가 적 B를 동시에 맞혀도 적 B의 예열은 3배가 아니라 `1 ÷ FR` 1단계만 오릅니다.
4. **사망 시 타이머 소멸**: 새로 등장한 적은 항상 진행도 `0`의 냉각 상태에서 시작합니다.

#### 타임라인 예시: 토리드 인카논 4체 교전(웜 리스타트 vs. 콜드 리셋)

**설정**: **[토리드](https://wfsim.app/weapons/Torid)(인카논)** 연사력 `8`(`0.125 s/틱`, 틱당 진행도 `+20.83%`), 하한 `20%`, 상승 `0.6 s`, 유예 `0.8 s`, 감쇠 `1.2 s`.
**대상**: **A**(주 빔 직격) · **B**(`2 m` 거리, `2.3 m` 구체 범위 내 + A의 `75%` 연쇄 피격) · **C**(`5 m`, B의 `75%` 연쇄 피격) · **D**(`12 m`, `t = 0.750 s`에 B의 `56.25%` 2단계 연쇄 범위 진입).

| 시각 및 사건 | 적 A(직격) | 적 B(구체 + 연쇄) | 적 C(75% 연쇄) | 적 D(늦게 진입) |
| --- | --- | --- | --- | --- |
| **`0.125 s` (1틱)** A 사격 시작 | 진행 `20.8%` → **36.7%** | 이중 피격도 **1회**만 진행 → **36.7%**(연쇄 `27.5%`) | 진행 `20.8%` → **36.7%**(`27.5%`) | 미피격 |
| **`0.625 s` (5틱)** 지속 사격 | **100.0%** | **100.0%** | **100.0%** | 미피격 |
| **`0.750 s` (6틱)** A 처치, B로 조준 전환, D 진입 | **사망**(신규 스폰은 0부터) | 주 대상으로 전환; **100.0% 유지** | **100.0%** 유지(`75.0%`) | 냉각 시작 → **36.7%**(`20.6%`) |
| **`1.250 s` (`0.5 s` 중단)** `idle = 0.375 s ≤ 0.8 s` | — | **감쇠 없음 → 100.0%** | **감쇠 없음 → 100.0%** | 감쇠 없음 → 진행 `41.7%` → **53.3%** |
| **`2.750 s` (`1.5 s` 중단)** 진행도 `-47.9%` 감쇠 | — | `52.1% + 20.8%` → **웜 78.3%** | **웜 78.3%** | `0% + 20.8%` → **콜드 36.7%** |

똑같이 `1.5 s` 사격을 멈췄는데도 완전 예열 상태였던 적 B·C는 **78.3%**로 복귀해 2틱 만에 100%를 되찾는 반면, 2틱만 맞았던 적 D는 바닥까지 빠져 **36.7%**로 초기화됩니다.


### 빔 무기별 예열 하한치

| 기본 하한 | 대표 무기 | 특수 곡선 파라미터(기본: 상승 `0.6 s` / 유지 `0.8 s` / 감쇠 `1.2 s`) |
| :---: | --- | --- |
| **100%(예열 없음)** | **[퓨리스](https://wfsim.app/weapons/Furis) / [MK1 퓨리스](https://wfsim.app/weapons/MK1-Furis)(인카논)**, **[버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary)(보조무기)**, **[오노스](https://wfsim.app/weapons/Onos)(인카논)** | 1틱부터 즉시 100% 피해 |
| **2%** | **[판타즈마](https://wfsim.app/weapons/Phantasma) / [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)** | 기본 연사력 `12` → 1틱 **15.6%** · 연사력 `24` → 1틱 **8.8%** |
| **10%** | **[팬서라](https://wfsim.app/weapons/Panthera) / [팬서라 프라임](https://wfsim.app/weapons/Panthera_Prime)(보조 발사)** | 상승 `0.8 s`, 유예 `0 s`, 빔 공용 타이머 |
| **20%** | **[토리드](https://wfsim.app/weapons/Torid)(인카논)**, **[보어](https://wfsim.app/weapons/Boar)(인카논)**, **[앰프렉스](https://wfsim.app/weapons/Amprex)**, **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**, **[뉴코어](https://wfsim.app/weapons/Nukor)**, **[스펙트라](https://wfsim.app/weapons/Spectra) / 반달**, **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**, **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)**, **[이그니스](https://wfsim.app/weapons/Ignis) / 레이스**, **[오큐코어](https://wfsim.app/weapons/Ocucor)**, **[아쏘다이](https://wfsim.app/weapons/Athodai) / 프라임(보조 발사)**, **[라크스퍼](https://wfsim.app/weapons/Larkspur) / 프라임**, **[베르글라](https://wfsim.app/weapons/Verglas) / 프라임** | **[바스무](https://wfsim.app/weapons/Basmu)** 보조 발사는 상승 `0.5 s`(감쇠 `1.0 s`); **[타지코어](https://wfsim.app/weapons/Tazicor)**는 빔 공용 타이머 |
| **30%** | **[엠볼리스트](https://wfsim.app/weapons/Embolist)** | 표준 `0.6 s` 곡선 |
| **40%** | **[엔카우스](https://wfsim.app/weapons/Enkaus)** | 표준 `0.6 s` 곡선 |
| **50%** | **[테넷 콴타](https://wfsim.app/weapons/Tenet_Quanta)** | **상승 `1.0 s`**, **유예 `2.0 s`**, **감쇠 `2.0 s`** |
| **60% / 80%** | **[컨벡트릭스](https://wfsim.app/weapons/Convectrix)**(주 발사 `60%` / 보조 발사 `80%`) | 표준 `0.6 s` 곡선 |
| **70%** | **[페이지](https://wfsim.app/weapons/Phage)** | 예열이 있는 빔 무기 중 최고 하한치 |

> [!BUILD]
> 1~2틱 만에 쓰러지는 일반 적 무리 상대로는 저하한 빔이 대부분의 시간을 100% 미만으로 보내게 됩니다. 이 때문에 예열이 없는 **[퓨리스](https://wfsim.app/weapons/Furis)(인카논)**(`100%` 하한)와 빠른 재장전으로 예열을 유지하는 **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**(`0.5 s ≤ 0.8 s` 유예)이 표기 DPS 이상으로 체감 화력이 뛰어납니다.

---

## 3. 사거리, 두께 꿰뚫기 및 연쇄 타게팅

### 절대 사거리 절단과 희귀 거리 감쇠
* 거의 모든 빔 무기는 최대 사거리까지 **100% 피해**를 입히고, 사거리를 넘으면 즉시 **0**으로 끊깁니다.
* **희귀 거리 감쇠 빔**: **[퓨리스](https://wfsim.app/weapons/Furis)(인카논)**(`10–16 m` 선형 감쇠), **[카타볼리스트](https://wfsim.app/weapons/Catabolyst) / [코다 카타볼리스트](https://wfsim.app/weapons/Coda_Catabolyst)**(`9–19 m` 구간에서 약 `2%`까지 감쇠).
* **시니스터 리치 / 루이너스 익스텐션**은 주 빔 길이(및 **[오큐코어](https://wfsim.app/weapons/Ocucor)** 촉수)만 늘리며 **연쇄 점프 거리는 절대 늘리지 않습니다**.

### 서로 독립된 두 가지 두께 꿰뚫기 규칙

| 메커니즘 | 작동 방식 | 해당 무기 |
| --- | --- | --- |
| **말단 반경 제한(`radius > 0`)** | 기본 및 모딩된 두께 꿰뚫기를 모두 무시하고 두께 꿰뚫기 깊이를 **`0`**으로 강제 고정 | **[토리드](https://wfsim.app/weapons/Torid)(인카논)**, **[이그니스](https://wfsim.app/weapons/Ignis) / 레이스**, **[글랙시온 반달](https://wfsim.app/weapons/Glaxion_Vandal)**, **[게이즈](https://wfsim.app/weapons/gaze_primary)(주무기)**, **[카타볼리스트](https://wfsim.app/weapons/Catabolyst) / 코다**, **[엠볼리스트](https://wfsim.app/weapons/Embolist)**, **[코르테지](https://wfsim.app/weapons/Cortege)** (**[보어](https://wfsim.app/weapons/Boar) 인카논**도 두께 꿰뚫기 비활성화) |
| **고유 무한 신체 관통** | 두께 꿰뚫기 깊이를 쓰지 않고 적을 무제한 관통하는 별도 충돌 무시 플래그(`radius == 0`에 지형 관통이 없으면 벽에서는 정지) | **[이그니스](https://wfsim.app/weapons/Ignis) / 레이스**, **[코르테지](https://wfsim.app/weapons/Cortege)**, **[판타즈마](https://wfsim.app/weapons/Phantasma) / 프라임**, **[오노스](https://wfsim.app/weapons/Onos)(인카논)**, **[아쏘다이](https://wfsim.app/weapons/Athodai) / 프라임(보조 발사)**(`+2 m` 지형 관통) |
| **다중 기점 두께 꿰뚫기 연쇄(`radius == 0`)** | 인간형 몸통 두께는 약 `0.5 m`. 관통된 모든 적이 **직접 타격**(멀티샷·헤드샷 가능)으로 인정되어 **각자 독립된 연쇄 세트를 생성** | **[앰프렉스](https://wfsim.app/weapons/Amprex)**, **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**, **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)**, **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**, **[라크스퍼](https://wfsim.app/weapons/Larkspur) / 프라임** |

### 헤드샷 경계 규칙
**주 빔 직접 타격(두께 꿰뚫기 포함)만 헤드샷이 가능합니다**(**[아쏘다이](https://wfsim.app/weapons/Athodai) / 프라임 보조 발사**는 `1×` 고정). 말단 구체, 연쇄, 자동 조준 보조 빔, 처치 생성 촉수는 항상 몸통 판정으로 고정됩니다.

### 연쇄 탐색 규칙
1. **지형 및 시야(LoS) 무시**: 적과 적 사이의 3D 직선 거리만 연쇄 사거리와 비교합니다.
2. **미피격 대상 우선, 그다음 최단 거리**: 같은 틱에 여러 기점이 연쇄할 때, 각 연쇄는 해당 틱에 아직 어떤 연쇄에도 맞지 않은 적 중 가장 가까운 대상을 우선 선택하며, 범위 내에 새 대상이 없을 때만 이미 맞은 적을 재타격합니다.
3. **단일 연쇄는 자기 경로로 되돌아가지 않음**: 같은 적에 대한 중복 연쇄 타격은 오직 **서로 다른 기점**에서만 발생합니다.
4. **정지 상태의 연쇄 경로는 결정론적**으로 동일하게 선택됩니다.

> [!BUILD]
> **[토리드](https://wfsim.app/weapons/Torid)(인카논)**, **[보어](https://wfsim.app/weapons/Boar)(인카논)**, **[이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)**에는 두께 꿰뚫기 모드를 절대 넣지 마세요 — 연쇄 기점이 하나도 늘지 않습니다. 반대로 **[앰프렉스](https://wfsim.app/weapons/Amprex)**, **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**, **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)**, **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**에 **두께 꿰뚫기 +2.2 m**를 장착하면 일렬로 선 적들을 관통해 독립된 직격 연쇄 기점 3개를 만들 수 있어 군중 화력이 최대 3배로 뜁니다.

---

## 4. 빔 무기 6대 아키타입

| 유형 | 확산 메커니즘 | 파생 타격 멀티샷 | 헤드샷 | 두께 꿰뚫기 모드 | 대표 무기 |
| --- | --- | :---: | :---: | :---: | --- |
| **1. 직격 / 광폭** | 단일 빔(일부 광폭 또는 신체 관통) | 주 빔만 | 주 빔만 | 가능 | **[퓨리스](https://wfsim.app/weapons/Furis)(인카논)**, **[시냅스](https://wfsim.app/weapons/Synapse)**, **[베르글라 프라임](https://wfsim.app/weapons/Verglas_Prime)**, **[아쏘다이 프라임](https://wfsim.app/weapons/Athodai_Prime)(보조)** |
| **2. 고유 다중 빔** | `2–7`개 빔이 한 대상에 병합 | 전체(2A) / 외곽만(2B) | 주 빔만 | 가능 | **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**, **[페이지](https://wfsim.app/weapons/Phage)**, **[컨벡트릭스](https://wfsim.app/weapons/Convectrix)**, **[테넷 콴타](https://wfsim.app/weapons/Tenet_Quanta)**, **[버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary)(보조무기)** |
| **3. 말단 구체** | 착탄점의 `radius > 0` 구체 | **불가**(구체 외곽 `1×`) | 주 빔만 | **불가**(`0`) | **[이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)**, **[글랙시온 반달](https://wfsim.app/weapons/Glaxion_Vandal)**, **[게이즈](https://wfsim.app/weapons/gaze_primary)(주무기)**, **[카타볼리스트](https://wfsim.app/weapons/Catabolyst)**, **[엠볼리스트](https://wfsim.app/weapons/Embolist)** |
| **4. 연쇄형** | 등비 감쇠(4A), 고정 비율(4B), 부채꼴 분기(4C) | **가능**(직격 기점 기준) | 주 빔만 | **가능** | **[앰프렉스](https://wfsim.app/weapons/Amprex)**, **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**, **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**, **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)**, **[라크스퍼 프라임](https://wfsim.app/weapons/Larkspur_Prime)**, **[버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary)(주무기)** |
| **5. 하이브리드 다중 기점** | 구체 + 연쇄(5A) 또는 자동 조준 + 연쇄(5B) | 직격/조준: **가능** · 구체 외곽: **불가** | 조준점 대상만 | **불가** | **[토리드](https://wfsim.app/weapons/Torid)(인카논)**, **[보어 프라임](https://wfsim.app/weapons/Boar_Prime)(인카논)** |
| **6. 처치 생성 촉수** | 처치 시 독립된 100% 빔 생성 | **가능** | 주 빔만 | 가능 | **[오큐코어](https://wfsim.app/weapons/Ocucor)** |

### 유형 1: 직격 및 광폭 빔
* **주무기**: **[시냅스](https://wfsim.app/weapons/Synapse) / [코다 시냅스](https://wfsim.app/weapons/Coda_Synapse)**, **[플럭스 라이플](https://wfsim.app/weapons/Flux_Rifle)**, 기본 **[글랙시온](https://wfsim.app/weapons/Glaxion)**, **[엔카우스](https://wfsim.app/weapons/Enkaus)**
* **보조무기**: **[퓨리스](https://wfsim.app/weapons/Furis) / [MK1 퓨리스](https://wfsim.app/weapons/MK1-Furis)(인카논)**([퓨리스](https://wfsim.app/weapons/Furis)는 `0.48 m` 광폭, MK1은 광선, `10–16 m` 감쇠, **예열 없음**), **[아쏘다이](https://wfsim.app/weapons/Athodai) / [아쏘다이 프라임](https://wfsim.app/weapons/Athodai_Prime)(보조 발사)**(`1.6 m` / `4.0 m` 광폭 탄창 전소, `2 m` 지형 관통 + 무한 신체 관통, 헤드샷 `1×`), **[감마코어](https://wfsim.app/weapons/Gammacor) / [사이노이드 감마코어](https://wfsim.app/weapons/Synoid_Gammacor)**, **[스펙트라](https://wfsim.app/weapons/Spectra) / 반달**, 기본 **[사이크론](https://wfsim.app/weapons/Cycron)**(배터리), 기본 **[뉴코어](https://wfsim.app/weapons/Nukor)**
* **센티넬 / 아크건**: **[베르글라](https://wfsim.app/weapons/Verglas) / [베르글라 프라임](https://wfsim.app/weapons/Verglas_Prime)**, **[아르탁스](https://wfsim.app/weapons/Artax)**, **[코르테지](https://wfsim.app/weapons/Cortege)**(무한 신체 관통)

### 유형 2: 고유 다중 빔 병합 무기
* **2A · 전체 빔 스케일링**: **[콴타](https://wfsim.app/weapons/Quanta) / 반달 / [테넷 콴타](https://wfsim.app/weapons/Tenet_Quanta)**(`2`빔, 사거리 `50 m`), **[컨벡트릭스](https://wfsim.app/weapons/Convectrix)**(베기 `2`빔, 하한 `60% / 80%`, 상태 이상 `45%`), **[버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary)(보조 키트건)**(자동 유도 촉수 `5`개, `1 m` 두께 꿰뚫기, **예열 없음**; 기본 상태 이상 총량을 5개 촉수에 균등 분할 — 예: `39% → 촉수당 7.8%`; 추가 멀티샷은 촉수당 상태 이상을 희석하지 않음).
* **2B · 외곽 전용 중심 빔 예외**: **[판타즈마](https://wfsim.app/weapons/Phantasma) / [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**(외곽 `5` + 중심 `1` = `6`, 무한 신체 관통, 하한 `2%`), **[페이지](https://wfsim.app/weapons/Phage)**(외곽 `6` + 중심 `1` = `7`, 기본 바이러스, 하한 `70%`).

### 유형 3: 말단 피해 구체 빔
착탄점 또는 최대 사거리에 구형 범위(`radius > 0`)를 생성합니다. 별도 폭발이 아니며 거리 감쇠가 없고, 직격 대상은 1회만 맞으며, 구체 외곽 피격 대상은 **멀티샷과 헤드샷이 미적용**됩니다. 두께 꿰뚫기는 **`0`**으로 고정되고, **파이어스톰 / 프라임드 파이어스톰**으로 반경이 늘어나며 **프라이머리 컴프레션은 0% 효과**입니다.
* **무기**: **[이그니스](https://wfsim.app/weapons/Ignis) / [이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)**(`3.0 m` 구체 + 무한 신체 관통), **[글랙시온 반달](https://wfsim.app/weapons/Glaxion_Vandal)**(`2.0 m`), **[게이즈](https://wfsim.app/weapons/gaze_primary)(주무기)**(`3.0 m`), **[카타볼리스트](https://wfsim.app/weapons/Catabolyst) / [코다 카타볼리스트](https://wfsim.app/weapons/Coda_Catabolyst)**(`0.7 m` + 급격한 거리 감쇠 + 재장전 수류탄), **[엠볼리스트](https://wfsim.app/weapons/Embolist)**(`1.0 m`, 하한 `30%`).

### 유형 4: 연쇄 빔

| 하위 유형 | 연쇄 규칙 | 무기 및 정확 파라미터 |
| --- | --- | --- |
| **4A · 등비 직렬** | `k`번째 점프가 기점의 `decay^k` 피해 | **[앰프렉스](https://wfsim.app/weapons/Amprex)**(`3`회 / `10 m` / `50%`: `50→25→12.5%`) · **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**(`3` / `8 m` / `50%`) · **[아토모스](https://wfsim.app/weapons/Atomos)**(`3` / `7 m` / `75%`) · **[라크스퍼](https://wfsim.app/weapons/Larkspur) / 프라임**(`3` / `6 m` / `80%`; 아크윙 `30 m`) · **[게이즈](https://wfsim.app/weapons/gaze_primary)(보조무기)**(`2` / `5 m` / `20%`, `1 m` 두께 꿰뚫기) · **[바스무](https://wfsim.app/weapons/Basmu) 보조 발사**(`2`빔 + `5` / `7 m` / `50%`) · **[타지코어](https://wfsim.app/weapons/Tazicor)**(`3` / `5 m`) |
| **4B · 고정 비율 직렬** | 모든 점프가 **고정 %** 피해(누적 감쇠 없음) | **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**(`2`회 / `9 m` / 각 고정 **`50%`**) · **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)**(`2`회 / `8 m` / 각 고정 **`60%`**, 기본 `1 m` 두께 꿰뚫기 + 배터리) |
| **4C · 부채꼴 분기** | 주 대상에서 동시에 여러 갈래 분기 | **[버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary)(주무기 키트건)**(`6 m` 이내 동시 `3`갈래 분기, 각 고정 **`70%`**) |

### 유형 5: 하이브리드 다중 기점 연쇄
* **5A · 구체 + 연쇄**: **[토리드](https://wfsim.app/weapons/Torid)(인카논)** — `2.3 m` 말단 구체 안의 모든 적이 각자 독립된 5회 연쇄를 생성합니다.
* **5B · 자동 조준 + 연쇄**: **[보어](https://wfsim.app/weapons/Boar) / [보어 프라임](https://wfsim.app/weapons/Boar_Prime)(인카논)** — `10°` 이내 최대 **3체**를 자동 조준하며, 각 대상이 **2회 연쇄**(`10 m`, `80%` 등비)를 일으켜 틱당 최대 **9체**를 타격합니다.

### 유형 6: 처치 생성 독립 빔
* **[오큐코어](https://wfsim.app/weapons/Ocucor)**: 조건을 만족하는 처치마다 **독립된 100% 에너지 촉수** 1개를 생성합니다(최대 `4`개, `40°` 포착 / `60°` 유지, 사거리 `20 m`, **루이너스 익스텐션**과 멀티샷 적용, 헤드샷 불가; 재장전 또는 탄창 소진 시 소멸). 단일 대상 상대로 휘어지는 촉수는 순수 시각 효과입니다(**추가 피해 0, 추가 상태 이상 0**).

> [!NOTE] 비전형 지속형 발사 무기
> **[오노스](https://wfsim.app/weapons/Onos)(인카논)**는 물리 발사체를 연속 발사하며(`5 m` 두께 꿰뚫기 + 무한 신체 관통, 예열 없음), **[팬서라](https://wfsim.app/weapons/Panthera) / [팬서라 프라임](https://wfsim.app/weapons/Panthera_Prime) 보조 발사**는 부유 톱날을 투사합니다(하한 `10%`, 상승 `0.8 s`, 빔 공용 타이머). 둘 다 일반 빔 연쇄나 구체 규칙을 따르지 않습니다.

---

## 5. 대표 무기 상세 분석

### 토리드(인카논) — 구체 × 연쇄 기하학 및 정반대 GunCO

* **기본 형태(유탄 + 독구름)**: `100` 독성 직격 + `3 m` 구름(초당 `40` 독성 × `10 s`); 여러 발의 유탄은 **구름이 독립 중첩**됩니다. **직격 5회**로 `170` 인카논 게이지가 가득 찹니다(타격당 `34`; 멀티샷 탄환 포함, 구름 미포함, 헤드샷 불필요).
* **인카논 형태(빔)**: `51` 독성 · 치명타 확률 `29%` · 치명타 배수 `3.1×` · 상태 이상 확률 `39%` · 연사력 `8` · 틱당 `1.0` 충전(`21.25 s` 게이지) · 사거리 `37 m` · 하한 `20%`(연사력 `8`에서 1틱 **`36.7%`**) · 두께 꿰뚫기 **비활성화**.
* **핵심 특이사항 5가지**:
  1. **정반대 GunCO 규칙**: 기본 형태(유탄 + 구름)는 **곱연산**이며 **진화 II 고정 기본 피해를 포함**합니다. 인카논 빔은 **합연산**이며 **진화 II 고정 기본 피해를 제외**합니다(진화 후 표기 기준 GunCO 증가폭이 절반으로 감소).
  2. **진화 II 플렌티풀 메이헴**: 보너스 멀티샷을 `1.6×` 증폭(`3.3` 표기 MS → `1 + 2.3 × 1.6 = 4.68` 유효 MS; DoT 약 `2.01×`)하는 대신 틱당 약 `3.3` 충전을 소모합니다(게이지 약 `6.4 s`).
  3. **`2.3 m` 구체 제한으로 두께 꿰뚫기 `0` 고정**.
  4. **모드 제한**: **시니스터 리치 / 컴버스쳔 빔** 장착 불가; **프라이머리 컴프레션**은 기본 구름에 `100%` 적용되지만 인카논 빔에는 **`0%`**입니다.
  5. **탄창 특전**: 진화 II 파이널 퓨설레이드 마지막 탄환 `+3` 멀티샷과 진화 III 익스텐디드 볼리 탄창 `+9`는 기본 형태에만 적용됩니다.

#### 토리드(인카논) 기하학 및 GunCO 계산 예시

**1. `2.3 m` 구체 × 독립 5회 연쇄(`7 m`, `75%` 등비)**
완전한 5회 연쇄 기점 1개의 합계는 `1 + 0.75 + 0.75² + 0.75³ + 0.75⁴ + 0.75⁵ =` **`3.288×`**(6타격)입니다. 적 몸통 반지름 `0.25 m` 기준(`도달 거리 = 구체 반경 + 0.25 m`):
* **단일 대상**: 항상 `1`타격(**`1.00×`**); 폭발 반경 모드는 무효.
* **`3.0 m` 간격 `3×3` 진형(반경 모드 없음)**: 도달 `2.55 m < 3.0 m` → **기점 `1`개**(`6`타격, **`3.29×`**).
* **같은 진형에 파이어스톰(`+24%`) / 프라임드 파이어스톰(`+44%`) 장착**: 도달 `3.10 m` / `3.56 m > 3.0 m` → **기점 `4`개** 포착(`24`타격, **`13.15×`** — 정확히 **`4.00×`** 상승). `2.34 m` 간격에서는 `+44%`가 **기점 `6`개**(`36`타격, **`19.73×`**)를 포착합니다.
* **`3×` 멀티샷 시 분할 적용**: 직격 기점 1개와 그 연쇄 5회(`6`타격)만 `3×` 멀티샷(`9×` DoT)을 받고, 구체 외곽 기점 3개와 그 연쇄 15회(`18`타격)는 **`1×`**로 고정됩니다.

**2. 진화 II 파이널 퓨설레이드(`+51` 기본)를 제외한 합연산 GunCO**
표기 피해는 `102`(`51 + 51`)이며 노모딩 치명타(`3.1×`)는 `316`입니다. GunCO 1중첩(`+40%`)과 상태 이상 1종이 있을 때 실제 타격은 `(102 + 51 × 0.4) × 3.1 =` **`380`**입니다(`102` 전체에 곱한 `443`이 아님).


### 판타즈마 프라임 — 2% 하한, 웜 리로드 및 중심 빔
* 고유 빔 `6`개(외곽 `5` + 중심 `1`), 빔당 피해 `15`(합계 `90`), 빔당 상태 이상 `22.2%`, 연사력 `12`, 틱당 `0.5`발(탄창 `11` = `1.83 s`), **재장전 `0.5 s`**, 무한 신체 관통, **하한 `2%`**.
* `0.5 s ≤ 0.8 s` 유예 시간 덕분에 같은 대상을 상대로 재장전해도 **100% 예열이 유지**되며, 새 적을 겨눌 때만 `15.6%`로 떨어집니다.

#### 단계별 계산: 판타즈마 프라임 +120% 멀티샷(헬스 체임버)

1. **연사력 `12`의 1틱**: `2% + 98% × (1 ÷ 7.2) =` **`15.61%`** → 화염 `+90%` 장착 시 1틱 화염 틱은 **`13`**, 최대 예열 시 **`85.5`**.
2. **멀티샷 `+120%` 추가**: 외곽 전용 스케일링으로 `5 × 2.2 + 1 =` **`12.0`개 빔**(정확히 `2×`). 틱당 상태 이상이 `266.4%`로 2배, 최대 예열 중첩당 화염이 `171.0`으로 2배가 되어 최대 예열 화염 DPS는 **`4.0×`**로 상승합니다.


### 쿠바 뉴코어 vs. 앰프렉스 — 고정 vs. 등비 연쇄와 두께 꿰뚫기
* **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)(고정 연쇄)**: `2`회 / `9 m` / 각 고정 **`50%`** → 3체 합계 `100% + 50% + 50% =` **`200%`**(2번째 점프가 `25%`로 떨어지지 않음). 여기에 치명타 배수 `5.0×`, 상태 이상 `50%`, GunCO에 산입되는 숨겨진 영구 **마이크로파** 상태 이상을 보유합니다.
* **[앰프렉스](https://wfsim.app/weapons/Amprex)(등비 + 두께 꿰뚫기 중첩)**: `3`회 / `10 m` / `50%` 등비 → 단일 기점 합계 `100% + 50% + 25% + 12.5% =` **`187.5%`**. **두께 꿰뚫기 `+2.2 m`**로 일렬로 선 인간형 3체(각 `0.5 m`)를 관통하면 3체 모두 직격 연쇄 기점이 되어 합계 **`562.5%`**에 도달합니다(**[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**, **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)**, **[라크스퍼](https://wfsim.app/weapons/Larkspur) / 프라임**도 동일 규칙).

### 보어 프라임(인카논) vs. 오큐코어 — 자동 조준 vs. 처치 촉수

| 구분 | [보어 프라임](https://wfsim.app/weapons/Boar_Prime)(인카논) | [오큐코어](https://wfsim.app/weapons/Ocucor) |
| --- | --- | --- |
| **발동 조건** | 즉시 발동; 사전 처치 불필요 | 조건 충족 처치당 촉수 `1`개(최대 `4`); 재장전/탄창 소진 시 초기화 |
| **단일 대상** | 주 빔 `1`개만 적용 | 주 빔 `1`개만 적용(휘어지는 촉수는 시각 효과 — **추가 피해/상태 이상 `0`**) |
| **다수 대상** | `10°` 내 `3`체 자동 조준, 각 `2`회 연쇄(`10 m`, `80%` 등비) → 최대 **`9`체**(최대 `7.32×`) | 촉수 `4`개로 **`5`체**(`40°`)에 각 `100%` 타격(연쇄 없음) |
| **멀티샷 및 헤드샷** | `3`개 빔과 연쇄 모두 멀티샷 적용; **조준점 대상만** 헤드샷 가능 | 촉수 `4`개 모두 멀티샷 적용, **헤드샷 불가**; 주 빔 및 모든 상태 이상 처치 시 촉수 생성(촉수 직격 처치는 불가) |
| **두께 꿰뚫기** | **비활성화** | 주 빔에 적용 |

### 이그니스 레이스 vs. 버미스플라이서(주무기 / 보조무기)
* **[이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)**: `27 m` 구간 무한 신체 관통(관통된 몸통에 멀티샷 적용) + 거리 감쇠 없는 `3.0 m` 말단 구체(도달 `30 m`; 외곽은 멀티샷·헤드샷 미적용); `3 m` 반경 제한으로 두께 꿰뚫기 깊이가 **`0`**에 고정되어 벽 관통이 불가하고 두께 꿰뚫기 모드도 무효입니다.
* **[버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary)(주무기)**(유형 4C): 하한 `20%`(상승 `0.6 s`); `6 m` 이내 최대 `3`갈래로 고정 `70%` 분기.
* **[버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary)(보조무기)**(유형 2A): **예열 없음(하한 `100%`)**, 자동 유도 촉수 `5`개 + `1 m` 두께 꿰뚫기; 기본 상태 이상 총량을 5개 촉수에 분할(`39% → 각 7.8%`; 모딩 멀티샷은 촉수당 상태 이상을 희석하지 않음).

---

## 6. 주류 빔 무기 한눈에 비교

> [!NOTE]
> **기본 1틱**은 `Floor + (1 - Floor) × min(1, 1 ÷ (기본 연사력 × T_rise))`로 계산되며 모딩 연사력에 따라 실시간 변동합니다.

| 무기 | 유형 | 기본 연사력 | 틱당 탄약 | 하한 → 기본 1틱 | 범위 확산 | 두께 꿰뚫기 모드 | 핵심 특징 |
| --- | --- | :---: | :---: | :---: | --- | :---: | --- |
| **[토리드](https://wfsim.app/weapons/Torid)(인카논)** | 5A | 8 | 1.0(게이지) | 20% → **36.7%** | `2.3 m` 구체; 각 적이 5회 연쇄(`7 m`, 75%) | **불가** | 구체에 파이어스톰 적용; 합연산 GunCO는 진화 II 제외 |
| **[보어 프라임](https://wfsim.app/weapons/Boar_Prime)(인카논)** | 5B | 8 | 1.0(게이지) | 20% → **36.7%** | `10°` 3체 자동 조준, 각 2회 연쇄(`10 m`, 80%) | **불가** | 3개 빔·연쇄 모두 멀티샷 적용; 조준점 대상만 헤드샷 |
| **[오큐코어](https://wfsim.app/weapons/Ocucor)** | 6 | 12 | 0.5 | 20% → **31.1%** | 최대 4 × 100% 처치 촉수(`40°`, `20 m`) | 가능 | 촉수 멀티샷 적용, 헤드샷 불가; 재장전/탄창 소진 시 초기화 |
| **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)** | 2B | 12 | 0.5 | **2%** → **15.6%** | 고유 무한 신체 관통 | 가능(벽) | 외곽 5 + 중심 1 = 6빔; `0.5 s` 재장전으로 100% 예열 유지 |
| **[페이지](https://wfsim.app/weapons/Phage)** | 2B | 12 | 0.5 | **70%** → **74.2%** | 조준 시 빔 수렴 | 가능 | 외곽 6 + 중심 1 = 7빔; 기본 바이러스; 최고 하한치 |
| **[컨벡트릭스](https://wfsim.app/weapons/Convectrix)** | 2A | 12 / 16 | 0.5 | **60%/80%** → **65.6%/82.1%** | 없음(기본 `0.6 m` 두께 꿰뚫기) | 가능 | 베기 비중 높은 2빔, 기본 상태 이상 `45%` |
| **[테넷 콴타](https://wfsim.app/weapons/Tenet_Quanta)** | 2A | 10 | 0.5 | **50%** → **55.0%** | 없음(표준 최장 `50 m` 사거리) | 가능 | 2빔; 상승 `1.0 s`, 유예 `2.0 s` |
| **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)** | 4B | 10 | 0.5 | 20% → **33.3%** | 2회 / `9 m` / 고정 **50%** | 가능 | 치명타 배수 `5.0×`; 숨겨진 마이크로파 GunCO 적용 |
| **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)** | 4B | 12 | 0.5 | 20% → **31.1%** | 2회 / `8 m` / 고정 **60%** | 가능(`1 m`) | 충전식 배터리; 두께 꿰뚫기 다중 기점 연쇄 |
| **[앰프렉스](https://wfsim.app/weapons/Amprex)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3회 / `10 m` / 50% 등비 | 가능 | 두께 꿰뚫기 다중 기점 연쇄 |
| **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3회 / `8 m` / 50% 등비 | 가능 | 두께 꿰뚫기 다중 기점 연쇄; `2.0 s` 재장전 시 예열 완전 초기화 |
| **[라크스퍼 프라임](https://wfsim.app/weapons/Larkspur_Prime)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3회 / `6 m` / 80% 등비(`50 m`) | 가능 | 아크건(아크윙 연쇄 `30 m`); 두께 꿰뚫기 다중 기점 |
| **[이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)** | 3 | 8 | 0.5 | 20% → **36.7%** | `3.0 m` 구체 + 무한 신체 관통 | **불가** | 별도 신체 관통 플래그; 파이어스톰 적용; 컴프레션 0% |
| **[카타볼리스트](https://wfsim.app/weapons/Catabolyst) / 코다** | 3 | 12 | 0.5 | 20% → **31.1%** | `0.7 m` 구체 + `9–19 m` 감쇠 + 수류탄 | **불가** | `0.7 m` 반경이 두께 꿰뚫기 깊이를 `0`으로 고정 |
| **[퓨리스](https://wfsim.app/weapons/Furis)(인카논)** | 1 | 12 | 1.0(게이지) | **100%(예열 없음)** | `0.48 m` 광폭(`10–16 m` 감쇠) | 가능 | 1틱부터 100% 피해; 합연산 GunCO는 진화 II 제외 |
| **[아쏘다이 프라임](https://wfsim.app/weapons/Athodai_Prime)(보조)** | 1 | 12 | 1.0 | 20% → **31.1%** | `4.0 m` 광폭 + 무한 신체 관통(`16 m`) | 가능(`2 m`) | 탄창 전소; 헤드샷 배율 `1×` 고정 |
| **[버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary)(주/보조)** | 4C / 2A | 12 | 0.5 | 주 20%→31.1% / 보조 **100%** | 주: 3 × 70% 분기(`6 m`); 보조: 5촉수 | 가능(보조 `1 m`) | 보조무기는 예열 없음; 5개 촉수가 기본 상태 이상 분할 |
| **[베르글라 프라임](https://wfsim.app/weapons/Verglas_Prime)** | 1 | 12 | **1.0** | 20% → **31.1%** | 없음 | 가능 | 틱당 `1.0`발; 센티넬은 몸통 조준(헤드샷 `0`) |

---

## 7. 흔한 오해 vs. 실제 메커니즘

> [!MYTH]
> **Myth**: 빔 무기의 첫 번째 틱은 항상 20%([판타즈마](https://wfsim.app/weapons/Phantasma)는 15%)로 고정되어 있고, 발사 키에서 손을 떼면 예열이 즉시 초기화된다.
> **Reality**: 1틱 판정 전에 예열 타이머가 `1 ÷ 연사력`초만큼 선행 진행되므로 첫 틱 배율은 연사력에 따라 동적으로 변합니다(**[판타즈마](https://wfsim.app/weapons/Phantasma)**의 실제 하한은 `2%`이며, 연사력 `12`일 때만 `15.6%`가 나옵니다). 또한 사격을 멈춰도 적마다 `0.8 s` 동안 100% 예열이 유지된 뒤 선형 감쇠합니다.

> [!MYTH]
> **Myth**: 멀티샷은 빔 무기에서도 소총처럼 선형으로만 피해를 늘린다.
> **Reality**: 직접 피해와 발동 횟수는 선형(`M`)이지만, 병합 멀티샷이 중첩당 기본 피해에도 `M`을 곱하므로 DoT(화염/독성/전기/가스/베기)는 **제곱(`M²`)**으로 증가합니다. 단, **[판타즈마](https://wfsim.app/weapons/Phantasma)**/**[페이지](https://wfsim.app/weapons/Phage)**의 중심 빔과 말단 구체 외곽 타격은 예외입니다.

> [!MYTH]
> **Myth**: 헌터 뮤니션즈는 빔 무기에서 틱당 1번만 판정하므로 효율이 떨어진다.
> **Reality**: 병합된 틱이 30% 확률을 1회만 굴리지만, 발동된 베기 중첩이 병합된 `M×` 기본 피해를 그대로 계승하므로 장기 기대 DPS는 일반 무기와 완전히 동일합니다.

> [!MYTH]
> **Myth**: 빔 사거리 모드나 폭발 반경 모드를 넣으면 연쇄 점프 거리도 늘어난다.
> **Reality**: **시니스터 리치 / 루이너스 익스텐션**은 주 빔(및 **[오큐코어](https://wfsim.app/weapons/Ocucor)** 촉수) 길이만 늘리고, **파이어스톰**은 말단 피해 구체만 키웁니다. 어느 쪽도 연쇄 점프 거리는 늘리지 못합니다.

> [!MYTH]
> **Myth**: 어떤 연쇄 빔이든 두께 꿰뚫기 모드를 넣으면 적을 관통해 연쇄 기점을 늘릴 수 있다.
> **Reality**: `radius > 0`인 빔(**[토리드](https://wfsim.app/weapons/Torid) 인카논**, **[카타볼리스트](https://wfsim.app/weapons/Catabolyst)**, **[이그니스](https://wfsim.app/weapons/Ignis)** 등)은 두께 꿰뚫기가 `0`으로 강제 고정되며, **[보어](https://wfsim.app/weapons/Boar) 인카논**도 두께 꿰뚫기가 비활성화됩니다. 오직 `radius == 0` 연쇄 빔(**[앰프렉스](https://wfsim.app/weapons/Amprex)**, **[테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion)**, **[테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron)**, **[쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor)**, **[라크스퍼](https://wfsim.app/weapons/Larkspur)**)만 두께 꿰뚫기로 추가 연쇄 기점을 얻습니다.

> [!MYTH]
> **Myth**: [토리드](https://wfsim.app/weapons/Torid)의 기본 형태와 인카논 형태는 같은 컨디션 오버로드(GunCO) 규칙을 쓴다.
> **Reality**: 완전히 정반대입니다. 기본 형태(유탄 + 구름)는 **곱연산**이며 진화 II 고정 기본 피해를 포함하고, 인카논 형태(빔)는 **합연산**이며 진화 II 고정 기본 피해를 제외합니다.

## Appendix: Complete Continuous Beam Weapon Index

| Weapon | Slot | Base FR | Ammo/Tick | Base Floor → Base Tick 1 |
| --- | :---: | :---: | :---: | :---: |
| [라크스퍼](https://wfsim.app/weapons/Larkspur) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [라크스퍼 프라임](https://wfsim.app/weapons/Larkspur_Prime) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [코르테지](https://wfsim.app/weapons/Cortege) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [베르글라](https://wfsim.app/weapons/Verglas) | Companion | 12 | 1 | 20% → 31.1% |
| [베르글라 프라임](https://wfsim.app/weapons/Verglas_Prime) | Companion | 12 | 1 | 20% → 31.1% |
| [아르탁스](https://wfsim.app/weapons/Artax) | Companion | 16.67 | 0.5 | 20% → 28.0% |
| [타지코어](https://wfsim.app/weapons/Tazicor) | Companion | 12 | 0.5 | 20% → 31.1% |
| [Lizzie](https://wfsim.app/weapons/Lizzie) | Exalted | 12 | 0.5 | 20% → 31.1% |
| [게이즈](https://wfsim.app/weapons/gaze_primary) | Primary | 12 | 0.5 | 20% → 31.1% |
| [글랙시온](https://wfsim.app/weapons/Glaxion) | Primary | 12 | 0.5 | 20% → 31.1% |
| [글랙시온 반달](https://wfsim.app/weapons/Glaxion_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [바스무（次要射线）](https://wfsim.app/weapons/Basmu) | Primary | 12 | 1 | 20% → 33.3% |
| [버미스플라이서](https://wfsim.app/weapons/vermisplicer_primary) | Primary | 12 | 0.5 | 20% → 31.1% |
| [보어](https://wfsim.app/weapons/Boar) | Primary | 7.5 | 1 | 20% → 37.8% |
| [보어 프라임](https://wfsim.app/weapons/Boar_Prime) | Primary | 8 | 1 | 20% → 36.7% |
| [시냅스](https://wfsim.app/weapons/Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [앰프렉스](https://wfsim.app/weapons/Amprex) | Primary | 12 | 0.5 | 20% → 31.1% |
| [엔카우스](https://wfsim.app/weapons/Enkaus) | Primary | 12 | 0.5 | 40% → 48.3% |
| [이그니스](https://wfsim.app/weapons/Ignis) | Primary | 8 | 1 | 20% → 36.7% |
| [이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith) | Primary | 8 | 0.5 | 20% → 36.7% |
| [컨벡트릭스](https://wfsim.app/weapons/Convectrix) | Primary | 12 | 0.5 | 60% → 65.6% |
| [컨벡트릭스（次要）](https://wfsim.app/weapons/Convectrix) | Primary | 16 | 0.5 | 80% → 82.1% |
| [코다 시냅스](https://wfsim.app/weapons/Coda_Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [콴타](https://wfsim.app/weapons/Quanta) | Primary | 12 | 0.5 | 20% → 31.1% |
| [콴타 반달](https://wfsim.app/weapons/Quanta_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [테넷 글랙시온](https://wfsim.app/weapons/Tenet_Glaxion) | Primary | 12 | 0.5 | 20% → 31.1% |
| [테넷 콴타](https://wfsim.app/weapons/Tenet_Quanta) | Primary | 10 | 0.5 | 50% → 55.0% |
| [토리드](https://wfsim.app/weapons/Torid) | Primary | 8 | 1 | 20% → 36.7% |
| [판타즈마](https://wfsim.app/weapons/Phantasma) | Primary | 12 | 0.5 | 2% → 15.6% |
| [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime) | Primary | 12 | 0.5 | 2% → 15.6% |
| [팬서라 프라임（次要）](https://wfsim.app/weapons/Panthera_Prime) | Primary | 2 | 1 | 10% → 66.2% |
| [팬서라（次要）](https://wfsim.app/weapons/Panthera) | Primary | 2 | 1 | 10% → 66.2% |
| [페이지](https://wfsim.app/weapons/Phage) | Primary | 12 | 0.5 | 70% → 74.2% |
| [플럭스 라이플](https://wfsim.app/weapons/Flux_Rifle) | Primary | 12 | 0.5 | 20% → 31.1% |
| [MK1 퓨리스](https://wfsim.app/weapons/MK1-Furis) | Secondary | 12 | 1 | 100% |
| [감마코어](https://wfsim.app/weapons/Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [게이즈](https://wfsim.app/weapons/gaze_secondary) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [뉴코어](https://wfsim.app/weapons/Nukor) | Secondary | 10 | 1 | 20% → 33.3% |
| [버미스플라이서](https://wfsim.app/weapons/vermisplicer_secondary) | Secondary | 12 | 0.5 | 100% |
| [사이노이드 감마코어](https://wfsim.app/weapons/Synoid_Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [사이크론](https://wfsim.app/weapons/Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [스펙트라](https://wfsim.app/weapons/Spectra) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [스펙트라 반달](https://wfsim.app/weapons/Spectra_Vandal) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [아쏘다이 프라임（次要）](https://wfsim.app/weapons/Athodai_Prime) | Secondary | 12 | 1 | 20% → 31.1% |
| [아쏘다이（次要）](https://wfsim.app/weapons/Athodai) | Secondary | 12 | 1 | 20% → 31.1% |
| [아토모스](https://wfsim.app/weapons/Atomos) | Secondary | 8 | 1 | 20% → 36.7% |
| [엠볼리스트](https://wfsim.app/weapons/Embolist) | Secondary | 8 | 0.5 | 30% → 44.6% |
| [오노스](https://wfsim.app/weapons/Onos) | Secondary | 2 | 1 | 100% |
| [오큐코어](https://wfsim.app/weapons/Ocucor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [카타볼리스트](https://wfsim.app/weapons/Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [코다 카타볼리스트](https://wfsim.app/weapons/Coda_Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [쿠바 뉴코어](https://wfsim.app/weapons/Kuva_Nukor) | Secondary | 10 | 0.5 | 20% → 33.3% |
| [테넷 사이크론](https://wfsim.app/weapons/Tenet_Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [퓨리스](https://wfsim.app/weapons/Furis) | Secondary | 12 | 1 | 100% |
