> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/ko/mechanics/extra-hits | Simulator: https://wfsim.app/ko/mechanics/extra-hits#extra-hit-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/extra-hits | Reuse: https://wfsim.app/ko/reuse

# 추가 타격(Extra Hits) 및 숨겨진 물리 패널

- **핵심 기능**: 비치명적 타격마다 고유 피해 숫자와 상태 이상 판정을 지닌 **별도의 2차 피해 인스턴스**를 생성
- **팩션 중첩 사다리**: 무기 타격 **`F¹`** → 추가 타격 **`F²`** → 추가 타격 DoT **`F³`** (**폭발 발동 자타**는 직격 **`F³`**)
- **DoT 기본 피해 규칙**: 피해가 있는 추가 타격은 `Modded Base`를 대체(**모든 속성이 DoT 기본 피해에 합류**); `0`피해(**디빌리테이트**)는 원본 기본 피해로 폴백
- **괄호 참조 출처**: **톡식 래쉬** → 무기 **숨겨진 IPS**(`271`개 형태) · **자타** → 발사체 직격 · **원소 탄약** → 적중 타격 그대로 복사
- **원소 탄약 슬롯**: **6개** 출처 전체가 **총기당 1슬롯** 공유(`Max > Medium > Low`); **인카논 형태**에서는 비활성화
- **처치 판정 함정**: 스크립트 추가 타격은 **약점 명중 프록시가 없음** — 마무리 처치 시 **데드헤드**, **갈바. 스코프**, **이베이드** 미발동


> [!TLDR] 한눈에 보기 — 추가 타격 빌드를 바꾸는 5가지 법칙
> * **팩션 피해가 3중 적용(`F³`)됩니다**: 추가 타격이 이미 `F¹`이 적용된 타격에 `F`를 한 번 더 곱하고(`F²`), 그 강제 DoT의 `Modded Base`를 대체하며 `F`를 세 번째 곱합니다(`F³`). **로어 + 프라임드 베인(`F = 2.55`) 조합은 추가 타격 DoT를 `16.58×`**로 증폭시키며, 총기의 모든 속성 모드(냉기·방사능 포함)가 DoT 기본 피해에 들어갑니다.
> * **톡식 래쉬는 발사체 총기에서 숨겨진 물리 패널을 읽습니다**: **271개 무기 형태**에서 무기 본체 행동 패널이 발사체 카드와 불일치합니다. **[아카리우스 프라임](https://wfsim.app/weapons/Akarius_Prime)**(카드 `100% 충격`, 숨겨진 `10/80/10`)에 **`+120% 관통`**을 넣으면 로켓 피해는 `0%` 오르지만 톡식 래쉬는 **`+34.3%`** 증가합니다.
> * **자타 위스퍼는 헤드샷 2중 적용과 폭발(Blast) 연동을 모두 갖춘 유일한 추가 타격입니다**: 발사체 직격 패널을 읽어 톡식 래쉬의 숨겨진 IPS 함정을 피하고, 5 m **폭발** 기폭마다 무기 속성을 복원한 **`F³`** 보이드 타격을 발생시키며 타격당 보이드 상태 이상은 최대 1회로 제한됩니다.
> * **6가지 원소 탄약 버프는 1슬롯을 두고 경쟁하며 인카논 형태에서는 멈춥니다**: **실큰 스트라이드**(`Max`)가 **리서플라이 / 데모니움 룬 / 상고대 / 가[스트로파](https://wfsim.app/weapons/Stropha)레시스**(`Medium`)를 덮어쓰고, 이들은 **[리코니펙스](https://wfsim.app/weapons/Reconifex)**(`Low`)를 덮어씁니다. 모두 인카논 형태에서 중단되지만, **데모니움 룬의 `+30% × 위력` 연사력**은 두 경우 모두 유지됩니다.
> * **밀리 듀플리케이트와 밀리 인플루언스는 정반대 시점의 스냅샷을 읽습니다**: **밀리 듀플리케이트**는 CO 적용 전 스냅샷(**컨디션 오버로드 `0%`**, 정확히 1단계 노란 치명타만)을 재생하고, **밀리 인플루언스**는 CO 적용 후 주 타격을 `20 m`로 확산합니다(`0%` 지분 강제 스탠스 상태 이상도 **`F³` 완전 기본 피해 DoT** 확산).

## 핵심 공식

| 메커니즘 | 공식 / 상수 | 적용 범위 및 예외 |
| --- | --- | --- |
| **어빌리티 추가 타격** | `ExtraHit = TriggerHit × Share × BracketCorr × SecondPart × F` | `TriggerHit`에 `F¹` 포함 → 추가 타격은 **`F²`**; **자타 위스퍼**만 `SecondPart` 유지, 나머지는 `1×` 고정 |
| **팩션 중첩 사다리** | `무기 타격 F¹ → 추가 타격 F² → 추가 타격 DoT F³` | `F = 1 + FactionMod + Roar`; **폭발 발동 자타**는 보이드 직격이 **`F³`** 도달 |
| **추가 타격 DoT 틱** | `DoT Tick = 0.5 × ExtraHit × (1 + MatchElem%) × S × F` | 피해가 있는 추가 타격은 `ModdedBase` 대체; `0`피해(**프라이머리 디빌리테이트**)는 원본 `ModdedBase` 폴백(여전히 `F³`) |
| **괄호 참조 출처** | `Card = 1 + ΣE + Σ(w_card × m_k)` vs `Hidden = 1 + ΣE + Σ(w_hidden × m_k)` | **원소 탄약**은 타격 복사(`1`); **자타**는 발사체 직격; **톡식 래쉬**는 숨겨진 행동 패널(`271`개 형태) |
| **밀리 듀플리케이트** | 1단계 노란 치명타 시 CO 적용 전 스냅샷 재생: **`0% CO`**, `F¹` 직격 / `F²` DoT | 치명타·상태 이상 새로 판정; 톡식 래쉬, 자타 위스퍼, 밀리 인플루언스 발동 불가 |
| **밀리 인플루언스** | CO 적용 후 숙주 타격을 `20 m` 확산: `F₁·F₂` 직격 / `F₁·F₂²` DoT(동일 팩션 **`F³`**) | 10종 속성 상태 이상 전체 확산; `0%` 지분 강제 상태 이상도 직격 `0`, DoT는 완전 기본 피해 |

---

## 1. 모든 추가 타격의 공통 법칙

일반 속성 버프(**쇼크 트루퍼** 등)는 무기 모드 풀에 합산됩니다. 반면 **추가 타격(Extra Hit)**은 적을 처치하지 않은 모든 타격 옆에 고유 피해 숫자와 상태 이상 판정을 가진 **별도의 2차 피해 인스턴스**를 생성합니다.

```text
Weapon Hit (F^1, Crit, Part)
  |-- Killing blow --> Stops (no Extra Hit)
  |-- Target survives --> Extra Hit (F^2, inherits Crit, no re-roll)
        * Toxic Lash     -> rebuilds bracket from weapon HIDDEN IPS (271 mismatched modes)
        * Xata's Whisper -> reads PROJECTILE direct panel + 2x weakpoint + triggers off Blast
        * Elemental Ammo -> copies landed quantized hit directly (1 shared slot: Max > Med > Low)
        --> Forced Status DoT uses Extra Hit as Modded Base (all elements enter base + F^3)
```

모든 어빌리티 추가 타격은 **5가지 공통 법칙**을 따릅니다:
1. **인스턴스별 개별 발동**: 모든 멀티샷 탄환, 직격, 폭발, 빔 틱, 연쇄 점프, 두께 꿰뚫기 타격, 도탄, 근접 베기, 지면 강타 파동이 각자 고유한 추가 타격을 일으킵니다.
2. **사망 대상 차단**: 트리거 타격이 대상을 처치하면 추가 타격은 발동하지 않습니다.
3. **치명타 계승, 재판정 없음**: 어빌리티 추가 타격은 완료된 트리거 타격(치명타·약점·`F¹` 포함)에 배율을 곱할 뿐, 치명타를 다시 굴리거나 **디바우어링 어트[리션](https://wfsim.app/weapons/Lesion)**을 제곱(`21× → 441×`)하지 않습니다.
4. **상호 연쇄 금지**: **톡식 래쉬**, **자타 위스퍼**, **원소 탄약**은 서로를 발동시키지 않으며, 함께 활성화하면 주 무기 타격에서 병렬로 각각 실행됩니다.
5. **실제 대상 방어 적용**: 각 추가 타격은 실드, 오버가드(보이드 `×1.5`), 방어력, 체력 저항을 실제로 거칩니다(독성은 실드 우회).

### 팩션 3중 적용 사다리

| 피해 단계 | 지수 | 프라임드 베인(`+55%`, `F = 1.55`) | 로어(`+100%`) + 프라임드 베인(`F = 2.55`) |
| --- | :---: | :---: | :---: |
| 무기 직접 타격 | `F¹` | `1.55×` | `2.55×` |
| 일반 무기 DoT / 폭발 기폭 | `F²` | `2.40×` | `6.50×` |
| **추가 타격 직격**(및 **밀리 인플루언스** 확산 직격) | **`F²`** | **`2.40×`** | **`6.50×`** |
| **추가 타격 DoT**(및 **폭발 발동 자타** / **인플루언스 DoT**) | **`F³`** | **`3.72×`** | **`16.58×`** |

### 상태 이상 기본 피해 대체 vs. 0피해 폴백

```text
Extra Hit Damage   = Trigger Hit × Share × Bracket Correction × F       (contains all elements + F²)
Extra Hit DoT Tick = 0.5 × Extra Hit Damage × (1 + MatchElem%) × S × F  (reaches F³)
```

* **모든 속성 모드가 DoT 기본 피해에 합류**: 냉기나 방사능 모드는 일반 독성 상태 이상을 올리지 못하지만, 톡식 래쉬·실큰 스트라이드·독성 리서플라이 아래에서는 트리거 타격을 키우고 → 추가 타격을 키우고 → 독성 DoT 기본 피해를 키웁니다.
* **일치 속성 이중 적용**: `+90% 독성`은 속성 괄호로 추가 타격을 키운 뒤, 강제 독성 DoT에 `(1 + 0.90)`을 한 번 더 곱합니다.
* **0피해 예외(**프라이머리 디빌리테이트**)**: `0%` 피해 분할은 대체할 값이 없으므로 강제 상태 이상이 **트리거 타격의 `Modded Base`**(속성 모드 제외)로 폴백하며, **`F³`**는 그대로 적용됩니다.

### 처치 귀속과 약점 처치 판정의 분기

마무리 처치는 트리거 무기에 귀속되지만, **약점 처치 조건은 두 갈래로 갈립니다**:

| 처치 시 조건 유형 | 예시 | 자타 / 원소 탄약 헤드샷 처치 | 톡식 래쉬 처치 |
| --- | --- | :---: | :---: |
| **일반 무기 처치** | **프라이머리 머시리스**, **갈바나이즈드 체임버** | **인정** | **인정** |
| **약점 명중 프록시 처치** | **프라이머리 / 세컨더리 데드헤드**, **갈바나이즈드 스코프 / 크로스헤어**, **Cyte-09 이베이드** | **불가**(약점 명중 프록시 없음) | **불가**(몸통 강제) |
| **단순 머리 부위 처치** | **팍스 볼트**, **[페리게일](https://wfsim.app/weapons/Perigale)**, **터네이셔스 본드**, 자리만 진화 | **인정**(머리 부위 복사) | **불가**(몸통 강제) |

> [!BUILD]
> 빌드가 **데드헤드**, **갈바나이즈드 스코프**, **Cyte-09 이베이드** 지속시간 연장에 의존한다면, 추가 타격이 적의 마지막 잔여 체력을 마무리할 때 **자타 위스퍼**나 **리서플라이**가 약점 처치 판정을 가로챌 수 있다는 점을 주의하세요.

### 추가 타격 11종 전체 일람

| 계열 | 구성원 | 기본 지분(`100%` 위력) | 속성 | 상태 이상 | 약점 | 괄호 / 스냅샷 | 폭발 연동 | 핵심 제약 |
| --- | --- | :---: | :---: | :---: | :---: | --- | :---: | --- |
| **행동 재구축** | **톡식 래쉬**(새린 3) | 총기/[글레이브](https://wfsim.app/weapons/Glaive) `30%` · 근접 `60%` | 독성 | **강제** | `1×` | 무기 **숨겨진 IPS** | 불가 | 근접 `2×`, 투척 [글레이브](https://wfsim.app/weapons/Glaive) `1×`; 지연 보조 발사 복귀 |
| **무기 패킷** | **자타 위스퍼**(자쿠 1) | `26%` | 보이드 | `1`회 판정(최대 1) | **`2×`** | 발사체 **직격** | **가능(`F³`)** | 5 m 폭발 주변 적 발동; `441×` 어트[리션](https://wfsim.app/weapons/Lesion) 차단 |
| **원소 탄약** | **실큰 스트라이드**(오락시아 4) | `40%` / 월 래치 `80%` | 독성 | **강제** | `1×` | 적중 타격 그대로 복사 | 불가 | **Max** 우선순위; 주/보조 + 배터리 가능; 인카논 불가 |
| **원소 탄약** | **리서플라이**(Cyte-09 2) | `25%` / 저격총 `50%` | 선택(10종) | **강제** | `1×` | 적중 타격 그대로 복사 | 불가 | **Med** 우선순위; 재장전 시 소멸; 배터리/서적/인카논 불가 |
| **원소 탄약** | **데모니움 룬**(우리엘) | `30%`(+연사력 `30%`) | 화염 | **강제** | `1×` | 적중 타격 그대로 복사 | 불가 | **Med** 우선순위; `10 s × 지속`; **인카논·오락시아 하에서도 연사력 유지** |
| **원소 탄약** | **상고대**(나린) | `50%`(고정) | 냉기 | **강제** | `1×` | 적중 타격 그대로 복사 | 불가 | **Med** 우선순위; 고정 `15 s`; 배터리 가능; 인카논 불가 |
| **원소 탄약** | **가[스트로파](https://wfsim.app/weapons/Stropha)레시스**(그렌델) | `15%–75%`(`5×15%`) | 가스 | **강제** | `1×` | 적중 타격 그대로 복사 | 불가 | **Med** 우선순위; 삼킨 적 수 비례(최대 5); 인카논 불가 |
| **원소 탄약** | **[리코니펙스](https://wfsim.app/weapons/Reconifex)** 재장전 | `25%`(고정) | 화염 | **강제** | `1×` | 적중 타격 그대로 복사 | 불가 | **Low** 우선순위(타 버프 덮어쓰기 불가); 재장전 시 소멸 |
| **0피해 분할** | **프라이머리 디빌리테이트** | `0%` | 분할 속성 | **강제** | `1×` | 트리거 `Modded Base`(`F³`) | 불가 | 주무기 아케인; 복합 상태 이상 10중첩 시 발동 |
| **근접 #1** | **밀리 듀플리케이트** | `100%`(1단계 치명타) | 동일 | 새로 판정 | 계승 | CO 전(`0%` CO, `F¹`/`F²`) | 불가 | 강공격/[글레이브](https://wfsim.app/weapons/Glaive)/파동 가능; 래쉬/자타/인플루언스 차단 |
| **근접 #2** | **밀리 인플루언스** | 속성 지분 | 상태 이상 확산 | **강제** | `1×`(`V₁` 헤드) | CO 후(`F₁·F₂` / `F₁·F₂²`) | 불가 | `20 m` 확산; `0%` 지분 강제 상태 이상도 완전 DoT |

---

## 2. 톡식 래쉬와 숨겨진 물리 패널


### 핵심 규칙, 근접 2× vs. 투척 글레이브 1×

**톡식 래쉬**(새린 3번, `20 / 24 / 26 / 30% × 위력`, 100% 강제 독성, **스포어즈** 포자 폭발, **컨테이젼 클라우드** 생성):
1. **근접 `2×` vs. 투척 [글레이브](https://wfsim.app/weapons/Glaive) `1×`**: 직접 휘두르기·베기·지면 강타는 **`2×`(`60% × 위력`)**를 받지만, 공중 **투척 [글레이브](https://wfsim.app/weapons/Glaive) 비행 및 강공격 폭발**은 원거리 타격으로 정산됩니다(**`1×` / `30% × 위력`**).
2. **몸통 `1×` 고정 및 상태 이상 출처 차단**: 모든 상태 이상 출처 피해를 거부합니다(**폭발 기폭, 전기 방전, 가스 구름은 톡식 래쉬를 발동시키지 못함**).
3. **항상 무기의 활성 충격 행동(impact behavior) 패널을 읽음**: 발사체 엔티티를 조회하지 않아 271개 형태의 숨겨진 IPS 불일치가 발생합니다.
4. **병합 후 버프 이중 적용**: 무조건적 병합 후 버프(라보스의 **베일런스 포메이션** 등)는 주 타격과 톡식 래쉬의 재구축 괄호를 모두 증폭시킵니다.
5. **단일 채널 `+1,596.875%` 상한**: 자타 위스퍼와 공유하는 제한으로, 단일 모딩 채널이 `15.96875×`(`511/32`)를 초과하면 정규화가 모든 채널을 비례 축소합니다.

#### 계산 증명: 위력 100%의 30% 톡식 래쉬가 일반 무기 독성 상태 이상을 앞서는 이유(+30.2%)

히트스캔 무기: 기본 피해 `100`, 기본 피해 모드 `+165%`(`2.65×`), 냉기 `+90%` + 독성 `+90%`(`2.80×`), 팩션 `+55%`(`F = 1.55`), 위력 `100%`(래쉬 `30%`), 무방어 몸통 타격:

| 항목 | 계산식 | 직격 / 틱 | 6틱 합계 | 팩션 |
| --- | --- | :---: | :---: | :---: |
| 모딩 기본 피해 | `100 × 2.65` | `265.0` | — | — |
| 무기 직접 타격 | `265 × 2.80 × 1.55` | **`1,150.1`** | — | `F¹` |
| 일반 무기 독성 DoT | `0.5 × 265 × 1.90 × 1.55²` | `604.8` | `3,629.0` | `F²` |
| 톡식 래쉬 추가 타격 | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | `F²` |
| **톡식 래쉬 강제 독성 DoT** | `0.5 × 534.8 × 1.90 × 1.55` | **`787.5`** | **`4,724.9`** | **`F³`** |

위력 `200%`(`60%`)에서는 틱당 `1,575.0`에 달해 일반 독성 상태 이상의 **`2.6×`**가 됩니다.


### 발사체 무기 카드와 톡식 래쉬가 불일치하는 이유

* **히트스캔 및 빔 무기**는 무기 본체의 충격 행동 패널에서 직접 피해를 산출합니다(카드와 행동 패널 100% 일치).
* **발사체 무기**(활, 런처, 볼트, 플라즈마 총기, 투척 보조무기, 투척 [글레이브](https://wfsim.app/weapons/Glaive))는 카드·직격·폭발 수치를 별도의 **발사체 엔티티**에 저장합니다. 쓰이지 않는 무기 본체 충격 행동 패널에는 **기본 3등분 템플릿(`33.3/33.3/33.3`)**이나 **상속된 모체 비율**이 그대로 남아 있습니다.

```text
Card Bracket       = 1 + ΣElem% + (w_card_I × m_I + w_card_P × m_P + w_card_S × m_S)
Toxic Lash Bracket = 1 + ΣElem% + (w_hidden_I × m_I + w_hidden_P × m_P + w_hidden_S × m_S)
```

속성 모드(`ΣElem%`)는 정상 작동하며, **물리 모드 및 리벤 IPS 능력치(`m_k`)는 오직 `w_hidden` 비율대로만 반영**됩니다.

#### 계산 증명: 아카리우스 프라임(+120% 관통이 로켓에는 +0%, 톡식 래쉬에는 +34.3%)

**[아카리우스 프라임](https://wfsim.app/weapons/Akarius_Prime)**의 카드는 **`100% 충격`**이지만 숨겨진 충격 행동 패널은 **`10% 충격 / 80% 관통 / 10% 베기`**입니다. 기본 피해 `100`, 속성 `+180%`(괄호 `2.80`), `F = 1.0`:

| 추가 모드 | 카드 괄호 | 로켓 타격 | 숨겨진 괄호 | 톡식 래쉬(30%) | 기준 대비 | 리서플라이(25%) | 기준 대비 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| 기준(`+180%` 속성) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% 충격**(**퍼멜**) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% 관통**(**[보어](https://wfsim.app/weapons/Boar)**) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% 베기**(**메임**) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |


### 숨겨진 패널 6가지 패턴(불일치 271개 형태)

| 숨겨진 패턴 | 형태 수 | 숨겨진 비중(충/관/베) | 대표 무기 |
| --- | :---: | :---: | --- |
| **기본 3등분** | `182` | `33.3 / 33.3 / 33.3` | **[액셀트라 프라임](https://wfsim.app/weapons/Acceltra_Prime)**, **[쿠바 브람마](https://wfsim.app/weapons/Kuva_Bramma)**, **[쿠바 자르](https://wfsim.app/weapons/Kuva_Zarr)**, **[볼터 프라임](https://wfsim.app/weapons/Boltor_Prime)**, **[레이텀](https://wfsim.app/weapons/Laetum)**(인카논), **[펜모어](https://wfsim.app/weapons/Phenmor)**(기본), **[쿠바 아얀가](https://wfsim.app/weapons/Kuva_Ayanga)**, **[라크스퍼 프라임](https://wfsim.app/weapons/Larkspur_Prime)**(충전), **[캐치문](https://wfsim.app/weapons/catchmoon_primary)**, 투척 근접/[글레이브](https://wfsim.app/weapons/Glaive) 13종 전체 |
| **고유 상속** | `49` | 무기별 고유 | **[아카리우스 프라임](https://wfsim.app/weapons/Akarius_Prime)**(`10/80/10`), **[레이텀](https://wfsim.app/weapons/Laetum)** 기본(`10/80/10`), **[펠락스](https://wfsim.app/weapons/Felarx)** 기본(`28/42/30`), **[알터녹스 프라임](https://wfsim.app/weapons/Alternox_Prime)**(`75/15/10`), **[쿠바 차쿠르](https://wfsim.app/weapons/Kuva_Chakkhurr)**(`37/29/34`), **[툼핑거](https://wfsim.app/weapons/tombfinger_primary)**(`0/50/50`), **[자이모스](https://wfsim.app/weapons/Zymos)**(`43/10/47`), **[벨로시투스](https://wfsim.app/weapons/Velocitus)**(`40/35/25`) |
| **순수 충격** | `27` | `100 / 0 / 0` | **[쿠바 오그리스](https://wfsim.app/weapons/Kuva_Ogris)**, **[에피타프 프라임](https://wfsim.app/weapons/Epitaph_Prime)**, **[란카](https://wfsim.app/weapons/Lanka)**, **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)**(인카논 범위), **[펜모어](https://wfsim.app/weapons/Phenmor)**(인카논), **[프리즈마 앙스트럼](https://wfsim.app/weapons/Prisma_Angstrum)**(인카논), **[마이터](https://wfsim.app/weapons/Miter)**(기본), **[코다 바소시스트](https://wfsim.app/weapons/Coda_Bassocyst)**, **[나간타카 프라임](https://wfsim.app/weapons/Nagantaka_Prime)**(보조) |
| **순수 속성(`0%` IPS)** | `10` | `0 / 0 / 0` | **[아스틸라 프라임](https://wfsim.app/weapons/Astilla_Prime)**, **[펠락스](https://wfsim.app/weapons/Felarx)**(인카논), **[세도 프라임](https://wfsim.app/weapons/Cedo_Prime)**(보조), **[바타코어](https://wfsim.app/weapons/Battacor)**, **[코린트](https://wfsim.app/weapons/Corinth)**(보조), **[아펜티스](https://wfsim.app/weapons/Afentis)**(기본) — 물리 모드 `+0%` |
| **순수 베기** | `2` | `0 / 0 / 100` | **[코모렉스](https://wfsim.app/weapons/Komorex)**, **[만도넬](https://wfsim.app/weapons/Mandonel)**(기본) — 베기 모드 `100%` 반영 |
| **순수 관통** | `1` | `0 / 100 / 0` | **[하르팍](https://wfsim.app/weapons/Harpak)**(보조 발사 작살) |

### 모드 전환 및 지연 보조 발사 복귀

* **인카논 및 보조 발사 전환**: **[펠락스](https://wfsim.app/weapons/Felarx)**(`28/42/30` → 인카논 `0/0/0`) · **[레이텀](https://wfsim.app/weapons/Laetum)**(`10/80/10` → `33/33/33`) · **[펜모어](https://wfsim.app/weapons/Phenmor)** 및 **[프리즈마 앙스트럼](https://wfsim.app/weapons/Prisma_Angstrum)**(`33/33/33` → `100% 충격`) · **[마이터](https://wfsim.app/weapons/Miter)**(`100% 충격` → `33/33/33`) · **[히스트릭스 프라임](https://wfsim.app/weapons/Hystrix_Prime)**(독성 가시 `60/10/30` vs 냉기/화염/전기 `33/33/33`) · **[알터녹스 프라임](https://wfsim.app/weapons/Alternox_Prime)**(`75/15/10` → 보조 `33/33/33`) · **[아이올락](https://wfsim.app/weapons/Aeolak)**(`33/33/33` → 보조 `37/29/34`).
* **투척 근접무기(**[글레이브 프라임](https://wfsim.app/weapons/Glaive_Prime)**, **[조리스](https://wfsim.app/weapons/Xoris)**, **[울프 슬레지](https://wfsim.app/weapons/Wolf_Sledge)**)**: 직접 휘두르기는 카드 IPS + 래쉬 `2×`; 투척/폭발은 `33/33/33` + 래쉬 `1×`로 전환됩니다.
* **지연 보조 발사(**[테넷 플링크스](https://wfsim.app/weapons/Tenet_Plinx)**, **[뷰보니코](https://wfsim.app/weapons/Bubonico) / [코다 뷰보니코](https://wfsim.app/weapons/Coda_Bubonico)**)**: 유탄/소용돌이가 터지기 전에 활성 행동이 주 발사로 복귀하므로 톡식 래쉬는 주 발사 패널을 평가합니다.
* **대기권 아크건**: 중화기 테이블이 기본 행동을 덮어씁니다(예: **[쿠바 아얀가](https://wfsim.app/weapons/Kuva_Ayanga)**는 `80% 베기`에서 `33/33/33`으로 변경).

---

## 3. 자타 위스퍼: 무기 귀속 패킷과 폭발 F³

### 약점 2중 적용, 보이드 1중첩 상한 및 디바우어링 어트리션 가드

**자타 위스퍼**(자쿠 1번, `20 / 22 / 24 / 26% × 위력` 보이드, 아크윙 우주 절반)는 완전한 무기 귀속 피해 패킷을 생성합니다:
1. **약점 및 헤드샷을 2중 적용하는 유일한 추가 타격**: 기본 `1,000` 타격이 `F = 1.55`로 `3×` 헤드샷(`4,650`)을 명중시키면, 톡식 래쉬(`30%`, 몸통 `1×`)는 `2,162.3`을 주지만 자타(`26%`, 2차 머리 `3×`)는 **`5,621.9`(`2.60×` 더 큼)**를 입힙니다.
2. **단일 상태 이상 판정, 최대 보이드 1중첩**: 상태 이상 확률이 `400%`여도 자타는 타격당 최대 1개의 보이드 상태 이상만 부여합니다.
3. **디바우어링 어트[리션](https://wfsim.app/weapons/Lesion) 가드**: 자타 실행 중 비치명타 `21×`를 억제해 `441×`로 제곱되는 것을 막습니다. 고정 치명타(**아케인 어벤저**, 관통)로 자타가 치명타를 띄워도 기본 치명타 배수가 `1.0×`이므로 **터네이셔스 본드**(`+1.2×`)나 **냉기** 같은 고정 치명타 피해 버프가 있을 때만 피해가 오릅니다.
4. **헬민스 슬롯 순서**: 자타와 톡식 래쉬는 어빌리티 슬롯 순서대로 처리되며 서로를 뮤트합니다(`1/2번` 자타는 `3번` 래쉬보다 먼저, `4번` 자타는 나중에 실행).

### 발사체 직격 분기

* **히트스캔, 빔, 근접**: 무기의 활성 충격 행동 패널을 읽습니다(톡식 래쉬와 동일).
* **발사체 무기**: **발사체의 직격 패널만** 읽습니다 — 직격에서는 톡식 래쉬의 숨겨진 IPS 불일치를 피하지만, **범위 폭발에서도 여전히 직격 패널을 읽습니다**. 예시: **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논 범위 폭발은 `70 관통 + 70 화염`이지만 직격은 `100% 충격`이므로, 범위 폭발에서도 `+120% 충격`은 자타를 `2.2×`로 키우고 `+120% 관통`은 `0%`입니다. 무기의 고정 추가 피해는 양수 기본 채널에 균등 분할됩니다.

### 폭발(Blast) 기폭 시너지(5 m 주변 적 F³)

**폭발** 기폭은 속성 모드 없이(`bracket = 1`) 이미 **`F²`**를 보유합니다. 톡식 래쉬와 원소 탄약은 상태 이상 출처 피해를 거부하므로 **자타 위스퍼만이 폭발 기폭에서 발동하는 유일한 추가 타격**이며, 여기에 **`F³`**를 더하고 **무기의 전체 속성/물리 괄호를 복원**합니다:
* **`1.5 s` 단일 중첩 만료**: 생존한 숙주에게 만료 중첩당 자타 1회 발동(`0.30 × Modded Base × F²`).
* **10중첩 또는 사망 시 `5 m` 폭발 범위**: 반경 `5 m` 내의 모든 생존 주변 적이 합산 폭발 피해(`3.0 × Σbases × F²`)를 받고, 각자 **`F³` + 전체 무기 괄호의 자타 1회**를 추가로 받습니다.

#### 계산 증명: 10중첩 폭발에서 발동한 26% 자타가 폭발 본체보다 더 강함(+13%)

모딩 기본 피해 `265`(`100` + `+165%`), 속성 `+180%`(`2.80×`), 팩션 `+55%`(`F = 1.55`), 위력 `100%`(자타 `26%`):
```text
10-Stack Blast AoE on 5 m neighbor (F², no elem)     = 3.0 × 265 × 1.55²            = 1,910.0
Xata's Whisper on that neighbor (F³ + 2.80× bracket) = 1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2
```
단일 `26%` 보이드 타격(`2,155.2`)이 10중첩 폭발 본체(`1,910.0`)를 **13%** 앞서며, 일반 몸통 직격에서 나온 자타(`463.5`)의 **`4.65×`**에 달합니다. 동시에 보이드 거품을 생성해 후속 탄환을 무리 안으로 끌어당깁니다.


---

## 4. 원소 탄약 계열(전체 6개 출처)

**실큰 스트라이드**(오락시아 4번), **리서플라이**(Cyte-09 2번), **데모니움 룬**(우리엘 패시브), **상고대**(나린 패시브), **가[스트로파](https://wfsim.app/weapons/Stropha)레시스**(그렌델 개조), **[리코니펙스](https://wfsim.app/weapons/Reconifex)** 액티브 재장전은 모두 **하나의 공용 원소 탄약 핸들러**를 거치며 **총기당 1슬롯**을 두고 경쟁합니다(두비리 디크리 및 유반 봉우리의 `50%` 냉기 나린의 얼음검 축복 포함).

### 공용 직접 복사 파이프라인과 1/32 양자화

1. **적중한 타격을 그대로 복사(숨겨진 IPS 불일치 없음)**: 물리/속성/보이드/타우 채널(마무리 일격·시네마틱 제외)에 걸쳐 `1/32`(`0.03125`) 단위로 양자화된 피해 비중을 합산합니다. 3등분 무기(`33.3% × 3`)는 각 채널이 `11/32`로 양자화되어 합계 `33/32 = 1.03125` — 무료 **`+3.125%`** 보너스가 붙습니다.
2. **100% 강제 상태 이상 및 `F² / F³` 사다리**: 무기의 모든 속성 모드를 DoT 기본 피해에 끌어들입니다(**가[스트로파](https://wfsim.app/weapons/Stropha)레시스** 가스의 경우 모든 무기 속성이 `75%` 추가 타격 기본 피해에 들어가고, 바깥쪽 가스 틱은 **레디드 가스** 같은 직접 가스 보너스만 참조).
3. **약점 `1×` 고정 및 치명타 완전 차단**: 고정 워프레임 치명타 버프로도 원소 탄약은 치명타가 발생하지 않습니다.
4. **기본 형태 주무기/보조무기 총기 전용**: **인카논 형태**에서는 비활성화되며(기본 형태는 적용), 근접무기·아크건·폭발 기폭·스크립트 추가 타격을 차단합니다(톡식 래쉬와 자타는 선택된 원소 탄약 버프와 병렬 실행).
5. **약점 명중 프록시 없음**: 마무리 처치 시 데드헤드, 갈바나이즈드 스코프/크로스헤어, Cyte-09 이베이드가 중첩/연장되지 않습니다.

### 6종 전체 비교 매트릭스 및 우선순위(`Max > Medium > Low`)

총기당 오직 **하나의** 원소 탄약 버프만 활성화됩니다. 등급(`Max > Medium > Low`) 순으로 선택되며 `Medium` 내에서는 최종 계산 지분이 가장 높은 버프가 우선하고, 상위 버프가 만료되면 하위 버프가 자동으로 복귀합니다:

| 속성 | **실큰 스트라이드**(오락시아 4) | **리서플라이**(Cyte-09 2) | **데모니움 룬**(우리엘) | **상고대**(나린) | **가[스트로파](https://wfsim.app/weapons/Stropha)레시스**(그렌델) | **[리코니펙스](https://wfsim.app/weapons/Reconifex)** 재장전 |
| --- | --- | --- | --- | --- | --- | --- |
| **속성** | **독성** | 선택 가능(**10종**) | **화염**(+ 연사력) | **냉기** | **가스** | **화염** |
| **기본 지분** | `40%`(월 래치 `80%`) | `25%`(저격총 / **[뉴트럴라이저](https://wfsim.app/weapons/Neutralizer)** `50%`) | `30%`(+연사력 `30%`) | 고정 `50%` | 적당 `15%`(5체 `75%`) | 고정 `25%` |
| **어빌리티 위력 적용** | **적용** | **적용**(시전 스냅샷) | **적용**(헬민스 이식 시 `100%`) | **미적용**(`15 s` 고정) | **미적용**(랭크 × 삼킨 수) | **미적용** |
| **분대 공유** | 본인 | **분대**(탄약 팩 2개) | **분대**(`10 s × 지속`) | 본인 / 클라이언트 룬 | 본인 | 본인 |
| **배터리 및 서적** | **가능** | **제외**(**[나타루크](https://wfsim.app/weapons/Nataruk)**, **[펄민](https://wfsim.app/weapons/Fulmin)**, **[세두](https://wfsim.app/weapons/Shedu)**, **[뷰보니코](https://wfsim.app/weapons/Bubonico)**, **[사이크론](https://wfsim.app/weapons/Cycron)**, **[플링크스](https://wfsim.app/weapons/Plinx)**, **[바스무](https://wfsim.app/weapons/Basmu)**, **[플럭스 라이플](https://wfsim.app/weapons/Flux_Rifle)**, **팍스 차지**, **[그리모어](https://wfsim.app/weapons/Grimoire)**) | **가능** | **가능** | **가능** | 해당 없음 |
| **인카논 형태** | **제외** | **제외** | **제외**(**연사력은 유지**) | **제외** | **제외** | 해당 없음 |
| **재장전 시 소멸** | 유지 | **소멸** | 유지 | 유지 | 유지(삼킨 적 > 0) | **소멸** |
| **슬롯 우선순위** | **Max(`1순위`)** | Medium(`2순위`) | Medium(`2순위`) | Medium(`2순위`) | Medium(`2순위`) | **Low(`3순위`)** |

* **우리엘의 분리 버프**: **데모니움 룬**의 `+30% × 위력` 연사력은 별도의 일반 연사력 버프(연사력 모드와 합연산)이므로, **인카논 형태**에서도, **실큰 스트라이드**가 원소 탄약 슬롯을 덮어쓴 상태에서도 계속 유지됩니다.
* **리서플라이와 비배터리 활**: 탄약 보유량을 쓰는 일반 활(**[드레드](https://wfsim.app/weapons/Dread)**, **[신타](https://wfsim.app/weapons/Cinta)**, **[패리스 프라임](https://wfsim.app/weapons/Paris_Prime)**)과 **[에피타프 프라임](https://wfsim.app/weapons/Epitaph_Prime)**은 리서플라이를 **받을 수 있으며**, 배터리 플래그가 붙은 **[나타루크](https://wfsim.app/weapons/Nataruk)**와 **팍스 차지** 키트건은 받을 수 없습니다.

### 애시드 쉘즈 및 시체 폭발 연쇄(`F¹ → F² → F³`)

**[소벡](https://wfsim.app/weapons/Sobek) / [쿠바 소벡](https://wfsim.app/weapons/Kuva_Sobek)**에서 **애시드 쉘즈**는 처치한 적을 `10 m` 반경에 `450 부식 + 적 기본 최대 체력의 45% 폭발` 피해로 터뜨립니다(선형 감쇠, 치명타 `0%`, 상태 이상 `0%`). 이 폭발은 무기 귀속이므로:
1. **폭발 `F¹`, 추가 타격 `F²`, 추가 타격 DoT `F³`**: 살아남은 주변 적이 `최대 체력 45%` 폭발을 기반으로 **자타 위스퍼**, **톡식 래쉬**, 활성 **원소 탄약**을 그대로 발동시킵니다.
2. **직접 추가 타격 처치는 연쇄되고, 상태 이상 처치는 연쇄되지 않음(업데이트 44.1.3)**: 폭발 직격 또는 추가 타격 직격으로 처치하면 주변 적의 애시드 쉘즈가 즉시 연쇄 폭발하지만, 애시드 쉘즈 추가 타격이 남긴 상태 이상/DoT로 뒤늦게 사망하면 애시드 쉘즈를 재발동하지 않습니다.

---

## 5. 0피해 상태 이상 분할: 프라이머리 디빌리테이트 vs. 세컨더리 인컴버

복합 상태 이상이 **10중첩**인 대상에게 **프라이머리 디빌리테이트**는 **`0%` 피해 추가 타격**을 생성해 구성 기본 속성 중 하나를 무작위로 강제 부여합니다(`50/50`, 기존 복합 중첩은 소모하지 않음):

| 10중첩 복합 속성 | `50/50` 기본 속성 분할 |
| --- | :---: |
| **폭발** / **방사능** / **가스** | 화염 또는 냉기 · 화염 또는 전기 · 화염 또는 독성 |
| **자성** / **바이러스** / **부식** | 냉기 또는 전기 · 냉기 또는 독성 · 전기 또는 독성 |

* **0피해 기본 피해 폴백 + `F³`**: 트리거 타격의 `Modded Base`(속성 모드 제외)를 참조하면서 **`F³`**를 그대로 적용합니다.
* **명중 부위 미복사**: 머리/약점 부위를 복사하지 않고 새 패킷을 생성합니다(**세컨더리 인컴버**는 기존 패킷을 변형하므로 명중 부위를 유지).
* **콜백당 중복 제거**: 한 타격에서 여러 조건 충족 복합 속성이 같은 기본 속성을 뽑으면 해당 속성은 최대 1중첩만 적용됩니다(서로 다른 속성이 나오면 모두 함께 적용).

---

## 6. 근접 추가 타격 아케인: 이중 스냅샷 분기

**밀리 듀플리케이트**와 **밀리 인플루언스**는 휘두르기의 **서로 다른 두 시점 스냅샷**을 포착하기 때문에 거울처럼 정반대로 작동합니다:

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

### 밀리 듀플리케이트: 1단계 노란 치명타 재생 및 0% CO
랭크 5(`100%` 확률)에서 **정확히 1단계 노란 치명타**일 때 타격을 재생합니다:
1. **모든 치명타 버프 이후 엄격한 1단계 판별**: 비치명타와 주황/빨간 치명타(`Tier ≥ 2`)를 거부합니다. **블러드 러쉬**, **[라스](https://wfsim.app/weapons/Wrath)풀 어드밴스**, **아케인 어벤저**, **관통**(`+5%–+25%`), **비질란티** 단계 상승이 모두 판별 *이전에* 적용됩니다(따라서 비질란티로 노랑→주황 승격 시 복제 실패).
2. **넓은 적용 범위**: 일반 공격, 강공격, **투척 [글레이브](https://wfsim.app/weapons/Glaive) 도탄 및 강공격 폭발**, 건블레이드 사격, **[콰서스](https://wfsim.app/weapons/Quassus)** 단검, 근접 에너지 파동(**[익절티드 블레이드](https://wfsim.app/weapons/Exalted_Blade)**, **[데저트 윈드](https://wfsim.app/weapons/Desert_Wind)**, **[시암](https://wfsim.app/weapons/Syam)**, **[코루펠](https://wfsim.app/weapons/Corufell)**, **[헤이트](https://wfsim.app/weapons/Hate)** 인카논)까지 포함합니다. 지면 강타 방사 파동(기본 치명타 `0%`)은 고정 치명타 버프가 필요합니다.
3. **2타에서 컨디션 오버로드 `0%`**: 1단계 이전 스냅샷을 DoT 타입 타격으로 재생하므로 컨디션 오버로드를 건너뛰며, 프레셔 포인트·스탠스/강공격 배율·팔로우 스루·약점 배율은 유지합니다.
4. **팩션 1회(`F¹`/`F²`) 및 교차 발동 없음**: 치명타와 상태 이상을 새로 판정하고 콤보는 `+0`, **섀터링 임팩트**는 재발동하며 **톡식 래쉬·자타 위스퍼·밀리 인플루언스·자기 자신은 절대 발동시키지 않습니다**.

### 밀리 인플루언스: CO 적용 후 스냅샷, 0% 지분 상태 이상 및 F³ 확산
근접 전기 상태 이상 시 `20%` 확률로 **`18 s`, `20 m`** 확산 창을 엽니다(시야 무시; 지속 중 갱신 불가):
1. **10종 속성 상태 이상 전체 확산**(강제 스탠스/강공격 속성 상태 이상 포함). 물리 IPS, 보이드, 공중 부양, 그리고 모든 스크립트 추가 타격 상태 이상은 제외됩니다(톡식 래쉬·자타·원소 탄약은 인플루언스를 열거나 확산시킬 수 없음).
2. **주 피해자 `V₁`의 배율을 1회 고정(`B₁`)**: `V₁`의 컨디션 오버로드, 근접 헤드샷(`3×`), 치명타, `F₁`이 `B₁`에 고정됩니다. 주변 적 `V₂`는 CO 재평가나 치명타 재판정 없이 `1×` 몸통 타격을 받습니다.
3. **`0%` 지분 강제 상태 이상도 완전 기본 피해 DoT 확산**:
   ```text
   Spread Direct = (B₁ × F₂) × element share         (F₁·F₂ = F² same faction; 0 if share is 0%)
   Spread DoT    = snapshots full (B₁ × F₂), ticks × F₂  (ignores share; F₁·F₂² = F³ same faction)
   ```

> [!BUILD]
> **밀리 듀플리케이트**는 주황 치명타 초과와 비질란티 세트를 피해 치명타 확률 `100%` 부근으로 맞춘 프레셔 포인트/기본 피해 빌드에 조합하세요. **밀리 인플루언스**는 **컨디션 오버로드** + **팩션**(`F³`) + 강제 속성 스탠스와 조합하면 `0%` 지분 강제 상태 이상조차 `20 m` 전역에 완전한 위력의 DoT로 퍼집니다.

---

## 7. 흔한 오해 vs. 실제 메커니즘

> [!MYTH]
> **Myth**: 자타 위스퍼와 톡식 래쉬는 발사체 무기에서 똑같은 숨겨진 물리 패널 불일치를 겪는다.
> **Reality**: 무기의 숨겨진 충격 행동 패널(`271`개 형태)을 읽는 것은 **톡식 래쉬**뿐입니다. **자타 위스퍼**는 **발사체의 직격 패널**을 읽으며(직격과 일치하되, **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논 같은 범위 폭발에서도 직격 IPS를 참조), **원소 탄약**은 적중한 타격을 그대로 복사해 불일치가 전혀 없습니다.

> [!MYTH]
> **Myth**: 투척 [글레이브](https://wfsim.app/weapons/Glaive)도 톡식 래쉬의 근접 `2×` 배율을 받는다.
> **Reality**: 직접 휘두르기·베기·지면 강타만 `2×`(`60% × 위력`)를 받으며, 공중 **투척 [글레이브](https://wfsim.app/weapons/Glaive) 비행과 강공격 폭발**은 원거리 타격(`1×`, `30% × 위력`) 및 `33.3/33.3/33.3` 투척 패널로 정산됩니다.

> [!MYTH]
> **Myth**: 자타 위스퍼나 리서플라이가 헤드샷으로 마무리 처치하면 데드헤드, 갈바나이즈드 스코프, Cyte-09 이베이드가 발동한다.
> **Reality**: 둘 다 약점 명중 프록시가 없는 스크립트 패킷을 생성합니다. 일반 처치(**머시리스**, **갈바나이즈드 체임버**)와 단순 머리 부위 판정(**팍스 볼트**, **[페리게일](https://wfsim.app/weapons/Perigale)**)은 정상 인정되지만, 명중 프록시 약점 처치(**데드헤드**, **갈바나이즈드 스코프/크로스헤어**, **이베이드**)는 인정되지 않습니다.

> [!MYTH]
> **Myth**: 상태 이상 100% 이상에서 자타 위스퍼는 보이드 중첩을 여러 번 걸거나 디바우어링 어트[리션](https://wfsim.app/weapons/Lesion)을 `441×`로 제곱시킨다.
> **Reality**: 자타는 상태 이상 판정을 1회만 수행해 **타격당 보이드 최대 1중첩**으로 제한되며, 실행 중 **디바우어링 어트[리션](https://wfsim.app/weapons/Lesion)**을 억제해 `21×`가 1회만 계승되고 절대 제곱되지 않습니다.

> [!MYTH]
> **Myth**: 밀리 듀플리케이트는 일반 공격에만 작동하고 컨디션 오버로드를 2타에 그대로 복사한다.
> **Reality**: **밀리 듀플리케이트**는 강공격·투척 [글레이브](https://wfsim.app/weapons/Glaive)·건블레이드·**[콰서스](https://wfsim.app/weapons/Quassus)**·에너지 파동을 포함한 모든 정확한 **1단계 노란 치명타**에 발동하며, CO 적용 전 스냅샷(**컨디션 오버로드 `0%`**, `F¹` 직격)을 재생하고 톡식 래쉬·자타·인플루언스를 발동시키지 못합니다.

> [!MYTH]
> **Myth**: 밀리 인플루언스로 확산된 `0%` 지분 강제 속성 상태 이상은 DoT 피해도 0이다.
> **Reality**: `20 m` 주변 적에게 주는 직접 확산 피해는 `0`이지만, 확산된 상태 이상은 주 대상의 **완전한** 기본 피해(`V₁` CO, 약점, 치명타, 동일 팩션 군중 **`F³`**)를 그대로 스냅샷합니다.

> [!MYTH]
> **Myth**: 톡식 래쉬와 자타 위스퍼의 속성 괄호 스케일링에는 상한이 없다.
> **Reality**: 괄호 재구축 도중 단일 모딩 피해 채널이 `15.96875×`(`511/32`)를 초과하면 정규화가 이를 절단하고 나머지 모든 채널을 비례 축소합니다.

---

## 8. 빠른 요약

| 질문 | 답변 |
| --- | --- |
| 팩션 피해는 몇 번 적용되나요? | 무기 타격 `F¹` → 추가 타격 `F²` → 추가 타격 DoT **`F³`**(**폭발 발동 자타**는 직격 `F³`). |
| 추가 타격 DoT가 무기 DoT보다 강한 이유는? | 피해가 있는 추가 타격은 자기 자신으로 `Modded Base`를 대체해 모든 속성 모드를 DoT 기본 피해에 넣고 `F³`까지 적용하기 때문입니다. |
| 자타 / 리서플라이 헤드샷 처치가 데드헤드를 건너뛰는 이유는? | 스크립트 추가 타격에 약점 명중 프록시가 없어 프록시 약점 처치 조건(**데드헤드**, **갈바. 스코프**, **이베이드**)이 인정되지 않기 때문입니다. |
| 발사체 무기에서 톡식 래쉬·자타·원소 탄약은 어떻게 다른가요? | **톡식 래쉬**는 숨겨진 무기 IPS(`271`개 형태; 투척 [글레이브](https://wfsim.app/weapons/Glaive) `1×`), **자타**는 발사체 직격 패널(범위 폭발 포함), **원소 탄약**은 양자화된 적중 타격을 그대로 복사합니다. |
| 여러 원소 탄약 버프가 중첩되거나 인카논 형태에서 작동하나요? | **아니요** — 6종 전체가 **1슬롯**을 공유(`실큰 스트라이드` > `리서플라이`/`데모니움`/`상고대`/`가스트로파레시스` > `리코니펙스`)하고 인카논 형태에서 중단됩니다(**데모니움 룬의 연사력**은 둘 다 유지). |
| [소벡](https://wfsim.app/weapons/Sobek)에서 애시드 쉘즈는 추가 타격과 어떻게 연동되나요? | 폭발이 `F¹`로 계산되어 주변 적에게 `F²` 추가 타격(DoT `F³`)을 발동하며, 직접 추가 타격 처치는 애시드 쉘즈를 연쇄시키지만 상태 이상 처치는 연쇄하지 않습니다(업데이트 44.1.3). |
| 어떤 추가 타격이 폭발(Blast) 기폭에서 발동하나요? | **자타 위스퍼만** 발동합니다 — `1.5 s` 만료와 `5 m` 생존 주변 적 모두에게 `F³` + 복원된 무기 괄호로 발동합니다. |
| 밀리 듀플리케이트와 밀리 인플루언스가 정반대로 움직이는 이유는? | **듀플리케이트**는 CO 전 스냅샷(`0%` CO, `F¹`, 1단계 노란 치명타만, 교차 발동 없음), **인플루언스**는 CO 후 스냅샷을 `20 m`로 확산(`F²` 직격, `0%` 지분 강제 상태 이상도 `F³` 완전 DoT)하기 때문입니다. |

## Appendix: Complete Weapon Hidden Physical Panel Index

### Custom Inherited Hidden IPS (49)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [그라틀러](https://wfsim.app/weapons/Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [그리모어](https://wfsim.app/weapons/Grimoire) | Alt-Fire | Secondary | 0% / 0% / 0% | 43% / 10% / 47% |
| [나간타카](https://wfsim.app/weapons/Nagantaka) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [나간타카 프라임](https://wfsim.app/weapons/Nagantaka_Prime) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [라이엇-848](https://wfsim.app/weapons/Riot-848) | — | Secondary | 0% / 100% / 0% | 25% / 25% / 50% |
| [레이텀](https://wfsim.app/weapons/Laetum) | Base | Secondary | 40% / 0% / 60% | 10% / 80% / 10% |
| [마라 데트론](https://wfsim.app/weapons/Mara_Detron) | — | Secondary | 0% / 0% / 0% | 50% / 25% / 25% |
| [바스무](https://wfsim.app/weapons/Basmu) | — | Primary | 0% / 0% / 0% | 35% / 35% / 30% |
| [발리스티카 프라임](https://wfsim.app/weapons/Ballistica_Prime) | Base | Secondary | 5% / 55% / 40% | 15% / 70% / 15% |
| [버즐락](https://wfsim.app/weapons/Buzlok) | Base | Primary | 50% / 40% / 10% | 80% / 15% / 5% |
| [벨로시투스](https://wfsim.app/weapons/Velocitus) | — | Archgun | 25% / 25% / 25% | 40% / 35% / 25% |
| [뷰보니코](https://wfsim.app/weapons/Bubonico) | Base | Primary | 4.9% / 31.7% / 46.3% | 40% / 35% / 25% |
| [세두](https://wfsim.app/weapons/Shedu) | — | Primary | 0% / 0% / 0% | 40% / 35% / 25% |
| [스테플로스](https://wfsim.app/weapons/Steflos) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [스테플로스 프라임](https://wfsim.app/weapons/Steflos_Prime) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [스피라](https://wfsim.app/weapons/Spira) | — | Secondary | 10% / 60% / 30% | 10% / 85% / 5% |
| [아르뷰셉](https://wfsim.app/weapons/Arbucep) | — | Archgun | 0% / 0% / 0% | 40% / 35% / 25% |
| [아이올락](https://wfsim.app/weapons/Aeolak) | Alt-Fire | Primary | 60% / 10% / 30% | 37% / 29% / 34% |
| [아카리우스](https://wfsim.app/weapons/Akarius) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [아카리우스 프라임](https://wfsim.app/weapons/Akarius_Prime) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [아티카](https://wfsim.app/weapons/Attica) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [알터녹스](https://wfsim.app/weapons/Alternox) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [알터녹스 프라임](https://wfsim.app/weapons/Alternox_Prime) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [오노스](https://wfsim.app/weapons/Onos) | — | Secondary | 0% / 100% / 0% | 30% / 70% / 0% |
| [유포나 프라임](https://wfsim.app/weapons/Euphona_Prime) | — | Secondary | 90% / 5% / 5% | 10% / 80% / 10% |
| [자이모스](https://wfsim.app/weapons/Zymos) | — | Secondary | 40% / 60% / 0% | 43% / 10% / 47% |
| [자크티](https://wfsim.app/weapons/Zakti) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [자크티 프라임](https://wfsim.app/weapons/Zakti_Prime) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [제갈](https://wfsim.app/weapons/Zhuge) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [제갈 프라임](https://wfsim.app/weapons/Zhuge_Prime) | — | Primary | 20% / 45% / 35% | 15% / 70% / 15% |
| [코다 헤마](https://wfsim.app/weapons/Coda_Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [코르바스 프라임](https://wfsim.app/weapons/Corvas_Prime) | — | Archgun | 44.8% / 0% / 0% | 80% / 10% / 10% |
| [쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [쿠바 차쿠르](https://wfsim.app/weapons/Kuva_Chakkhurr) | — | Primary | 100% / 0% / 0% | 37% / 29% / 34% |
| [테넷 디플로스](https://wfsim.app/weapons/Tenet_Diplos) | Aimed | Secondary | 40% / 32% / 28% | 43% / 10% / 47% |
| [툼핑거](https://wfsim.app/weapons/tombfinger_primary) | — | Primary | 72.9% / 0% / 0% | 0% / 50% / 50% |
| [툼핑거](https://wfsim.app/weapons/tombfinger_secondary) | — | Secondary | 42.5% / 26.6% / 0% | 0% / 50% / 50% |
| [트럼나](https://wfsim.app/weapons/Trumna) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [트럼나 프라임](https://wfsim.app/weapons/Trumna_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [트윈 그렘린즈](https://wfsim.app/weapons/Twin_Gremlins) | — | Secondary | 33.3% / 33.3% / 33.3% | 10% / 70% / 20% |
| [펄민](https://wfsim.app/weapons/Fulmin) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [펄민 프라임](https://wfsim.app/weapons/Fulmin_Prime) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [펠락스](https://wfsim.app/weapons/Felarx) | Base | Primary | 20% / 36% / 44% | 28% / 42% / 30% |
| [프리즈마 트윈 그렘린즈](https://wfsim.app/weapons/Prisma_Twin_Gremlins) | — | Secondary | 11% / 47% / 42% | 10% / 70% / 20% |
| [플럭투스](https://wfsim.app/weapons/Fluctus) | — | Archgun | 20% / 10% / 70% | 10% / 10% / 80% |
| [하르팍](https://wfsim.app/weapons/Harpak) | Base | Primary | 10% / 75% / 15% | 75% / 15% / 10% |
| [헤마](https://wfsim.app/weapons/Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [히스트릭스](https://wfsim.app/weapons/Hystrix) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |
| [히스트릭스 프라임](https://wfsim.app/weapons/Hystrix_Prime) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |

### Pure Impact (100% / 0% / 0%) (27)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [EFV-8 마스](https://wfsim.app/weapons/EFV-8_Mars) | Charged | Secondary | 26.7% / 73.3% / 0% | 100% / 0% / 0% |
| [나간타카](https://wfsim.app/weapons/Nagantaka) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [나간타카 프라임](https://wfsim.app/weapons/Nagantaka_Prime) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [란카](https://wfsim.app/weapons/Lanka) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [래트론](https://wfsim.app/weapons/Latron) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [래트론 레이스](https://wfsim.app/weapons/Latron_Wraith) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [래트론 프라임](https://wfsim.app/weapons/Latron_Prime) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [마이터](https://wfsim.app/weapons/Miter) | Charged | Primary | 5% / 5% / 90% | 100% / 0% / 0% |
| [버즐락](https://wfsim.app/weapons/Buzlok) | Alt-Fire | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [불클락](https://wfsim.app/weapons/Vulklok) | — | Companion | 0% / 0% / 0% | 100% / 0% / 0% |
| [세큐라 펜타](https://wfsim.app/weapons/Secura_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [앙스트럼](https://wfsim.app/weapons/Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |
| [에피타프](https://wfsim.app/weapons/Epitaph) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [에피타프 프라임](https://wfsim.app/weapons/Epitaph_Prime) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [엔카우스](https://wfsim.app/weapons/Enkaus) | Alt-Fire | Primary | 0% / 25% / 0% | 100% / 0% / 0% |
| [오그리스](https://wfsim.app/weapons/Ogris) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [카민 펜타](https://wfsim.app/weapons/Carmine_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [코다 바소시스트](https://wfsim.app/weapons/Coda_Bassocyst) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [쿠바 오그리스](https://wfsim.app/weapons/Kuva_Ogris) | — | Primary | 70% / 30% / 0% | 100% / 0% / 0% |
| [쿠바 톤코어](https://wfsim.app/weapons/Kuva_Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [톤코어](https://wfsim.app/weapons/Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [팬서라](https://wfsim.app/weapons/Panthera) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [팬서라 프라임](https://wfsim.app/weapons/Panthera_Prime) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [퍼게이터 1](https://wfsim.app/weapons/Purgator_1) | — | Primary | 45% / 55% / 0% | 100% / 0% / 0% |
| [펜모어](https://wfsim.app/weapons/Phenmor) | Incarnon | Primary | 0% / 0% / 57.1% | 100% / 0% / 0% |
| [펜타](https://wfsim.app/weapons/Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [프리즈마 앙스트럼](https://wfsim.app/weapons/Prisma_Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |

### Pure Elemental — 0% Physical (0% / 0% / 0%) (10)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [바타코어](https://wfsim.app/weapons/Battacor) | — | Primary | 0% / 36.4% / 0% | 0% / 0% / 0% |
| [사이오티드](https://wfsim.app/weapons/Scyotid) | Base | Secondary | 0% / 20% / 0% | 0% / 0% / 0% |
| [세도](https://wfsim.app/weapons/Cedo) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [세도 프라임](https://wfsim.app/weapons/Cedo_Prime) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [아스틸라](https://wfsim.app/weapons/Astilla) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [아스틸라 프라임](https://wfsim.app/weapons/Astilla_Prime) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [아펜티스](https://wfsim.app/weapons/Afentis) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |
| [아펜티스 프라임](https://wfsim.app/weapons/Afentis_Prime) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |
| [코린트](https://wfsim.app/weapons/Corinth) | Alt-Fire | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [펠락스](https://wfsim.app/weapons/Felarx) | Incarnon | Primary | 33.3% / 0% / 0% | 0% / 0% / 0% |

### Pure Slash (0% / 0% / 100%) (2)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [만도넬](https://wfsim.app/weapons/Mandonel) | — | Archgun | 0% / 22.2% / 0% | 0% / 0% / 100% |
| [코모렉스](https://wfsim.app/weapons/Komorex) | — | Primary | 10% / 42% / 48% | 0% / 0% / 100% |

### Pure Puncture (0% / 100% / 0%) (1)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [하르팍](https://wfsim.app/weapons/Harpak) | Alt-Fire | Primary | 40% / 50% / 10% | 0% / 100% / 0% |

### Default Equal Thirds (33.3% / 33.3% / 33.3%) (182)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [MK1 스트런](https://wfsim.app/weapons/MK1-Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [MK1 쿠나이](https://wfsim.app/weapons/MK1-Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1 쿠나이](https://wfsim.app/weapons/MK1-Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [MK1 패리스](https://wfsim.app/weapons/MK1-Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1 패리스](https://wfsim.app/weapons/MK1-Paris) | Incarnon | Primary | 16.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [감마코어](https://wfsim.app/weapons/Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [고르곤](https://wfsim.app/weapons/Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [고르곤 레이스](https://wfsim.app/weapons/Gorgon_Wraith) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [그리모어](https://wfsim.app/weapons/Grimoire) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [글레이브](https://wfsim.app/weapons/Glaive) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [글레이브 프라임](https://wfsim.app/weapons/Glaive_Prime) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [나타루크](https://wfsim.app/weapons/Nataruk) | — | Primary | 0% / 72% / 28% | 33.3% / 33.3% / 33.3% |
| [눈차사](https://wfsim.app/weapons/Nunchasa) | Alt-Fire | Primary | 0% / 25% / 25% | 33.3% / 33.3% / 33.3% |
| [눈차사](https://wfsim.app/weapons/Nunchasa) | Charged | Primary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [다이큐](https://wfsim.app/weapons/Daikyu) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [다이큐 프라임](https://wfsim.app/weapons/Daikyu_Prime) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [데라](https://wfsim.app/weapons/Dera) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [데라 반달](https://wfsim.app/weapons/Dera_Vandal) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [데트론](https://wfsim.app/weapons/Detron) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [듀얼 세스트라](https://wfsim.app/weapons/Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [드락군](https://wfsim.app/weapons/Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [드레드](https://wfsim.app/weapons/Dread) | Base | Primary | 5% / 5% / 90% | 33.3% / 33.3% / 33.3% |
| [드레드](https://wfsim.app/weapons/Dread) | Incarnon | Primary | 25% / 0% / 25% | 33.3% / 33.3% / 33.3% |
| [디스페어](https://wfsim.app/weapons/Despair) | Base | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [디스페어](https://wfsim.app/weapons/Despair) | Incarnon | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [라크스퍼](https://wfsim.app/weapons/Larkspur) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [라크스퍼 프라임](https://wfsim.app/weapons/Larkspur_Prime) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [락타 발리스티카](https://wfsim.app/weapons/Rakta_Ballistica) | Charged | Secondary | 5% / 90% / 5% | 33.3% / 33.3% / 33.3% |
| [락타 발리스티카](https://wfsim.app/weapons/Rakta_Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [락타 세르노스](https://wfsim.app/weapons/Rakta_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [레이저 라이플](https://wfsim.app/weapons/Laser_Rifle) | — | Companion | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [레이텀](https://wfsim.app/weapons/Laetum) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [렉스](https://wfsim.app/weapons/Lex) | Incarnon | Secondary | 30% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [렉스 프라임](https://wfsim.app/weapons/Lex_Prime) | Incarnon | Secondary | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [렌즈](https://wfsim.app/weapons/Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [마이터](https://wfsim.app/weapons/Miter) | Incarnon | Primary | 20% / 10% / 70% | 33.3% / 33.3% / 33.3% |
| [멀트론](https://wfsim.app/weapons/Multron) | — | Companion | 0% / 100% / 0% | 33.3% / 33.3% / 33.3% |
| [모르가](https://wfsim.app/weapons/Morgha) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [모르가](https://wfsim.app/weapons/Morgha) | Base | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [뮤탈리스트 세르노스](https://wfsim.app/weapons/Mutalist_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [뮤탈리스트 콴타](https://wfsim.app/weapons/Mutalist_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [뮤탈리스트 콴타](https://wfsim.app/weapons/Mutalist_Quanta) | Base | Primary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [발리스티카](https://wfsim.app/weapons/Ballistica) | Charged | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [발리스티카](https://wfsim.app/weapons/Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [발리스티카 프라임](https://wfsim.app/weapons/Ballistica_Prime) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [벡티스](https://wfsim.app/weapons/Vectis) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [벡티스 프라임](https://wfsim.app/weapons/Vectis_Prime) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [볼터](https://wfsim.app/weapons/Boltor) | Base | Primary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [볼터](https://wfsim.app/weapons/Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [볼터 프라임](https://wfsim.app/weapons/Boltor_Prime) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [볼터 프라임](https://wfsim.app/weapons/Boltor_Prime) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [볼토](https://wfsim.app/weapons/Bolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [뷰보니코](https://wfsim.app/weapons/Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [사이노이드 감마코어](https://wfsim.app/weapons/Synoid_Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [사이노이드 시뮬러](https://wfsim.app/weapons/Synoid_Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [사이아넥스](https://wfsim.app/weapons/Cyanex) | Alt-Fire | Secondary | 4% / 42% / 54% | 33.3% / 33.3% / 33.3% |
| [사이아넥스](https://wfsim.app/weapons/Cyanex) | Base | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [사이오티드](https://wfsim.app/weapons/Scyotid) | Semi-Auto | Secondary | 0% / 20% / 0% | 33.3% / 33.3% / 33.3% |
| [생티 캐스타나스](https://wfsim.app/weapons/Sancti_Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [세라타](https://wfsim.app/weapons/Cerata) | Throw | Melee | 16.4% / 19.4% / 25.9% | 33.3% / 33.3% / 33.3% |
| [세르노스](https://wfsim.app/weapons/Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [세르노스 프라임](https://wfsim.app/weapons/Cernos_Prime) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [세스트라](https://wfsim.app/weapons/Cestra) | Base | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [세스트라](https://wfsim.app/weapons/Cestra) | Incarnon | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [세큐라 듀얼 세스트라](https://wfsim.app/weapons/Secura_Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [세펄크럼](https://wfsim.app/weapons/Sepulcrum) | Alt-Fire | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [세펄크럼](https://wfsim.app/weapons/Sepulcrum) | Base | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [수프라](https://wfsim.app/weapons/Supra) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [수프라 반달](https://wfsim.app/weapons/Supra_Vandal) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [스커지](https://wfsim.app/weapons/Scourge) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [스커지 프라임](https://wfsim.app/weapons/Scourge_Prime) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [스탈타](https://wfsim.app/weapons/Stahlta) | Base | Primary | 14% / 32% / 54% | 33.3% / 33.3% / 33.3% |
| [스탈타](https://wfsim.app/weapons/Stahlta) | Charged | Primary | 20% / 30% / 50% | 33.3% / 33.3% / 33.3% |
| [스태티코어](https://wfsim.app/weapons/Staticor) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [스터그](https://wfsim.app/weapons/Stug) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [스터그](https://wfsim.app/weapons/Stug) | Incarnon | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [스트런](https://wfsim.app/weapons/Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [스트런 레이스](https://wfsim.app/weapons/Strun_Wraith) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [스트런 프라임](https://wfsim.app/weapons/Strun_Prime) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [스팅어](https://wfsim.app/weapons/Stinger) | — | Companion | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [스포로트릭스](https://wfsim.app/weapons/Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [스포어레이서](https://wfsim.app/weapons/sporelacer_primary) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [스포어레이서](https://wfsim.app/weapons/sporelacer_secondary) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [스피라 프라임](https://wfsim.app/weapons/Spira_Prime) | — | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [시뮬러](https://wfsim.app/weapons/Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [신타](https://wfsim.app/weapons/Cinta) | — | Primary | 0% / 80% / 20% | 33.3% / 33.3% / 33.3% |
| [아에그리트](https://wfsim.app/weapons/Aegrit) | — | Secondary | 50% / 20% / 30% | 33.3% / 33.3% / 33.3% |
| [아이올락](https://wfsim.app/weapons/Aeolak) | Base | Primary | 25% / 38.3% / 28.3% | 33.3% / 33.3% / 33.3% |
| [아크리드](https://wfsim.app/weapons/Acrid) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [아크볼토](https://wfsim.app/weapons/Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [아크볼토 프라임](https://wfsim.app/weapons/Akbolto_Prime) | — | Secondary | 10% / 86% / 4% | 33.3% / 33.3% / 33.3% |
| [아크손돌](https://wfsim.app/weapons/Aksondol) | — | Secondary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [아토모스](https://wfsim.app/weapons/Atomos) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [아펜티스](https://wfsim.app/weapons/Afentis) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [아펜티스 프라임](https://wfsim.app/weapons/Afentis_Prime) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [알터녹스](https://wfsim.app/weapons/Alternox) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [알터녹스 프라임](https://wfsim.app/weapons/Alternox_Prime) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [앙스트럼](https://wfsim.app/weapons/Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [액셀트라](https://wfsim.app/weapons/Acceltra) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [액셀트라 프라임](https://wfsim.app/weapons/Acceltra_Prime) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [엑설지스](https://wfsim.app/weapons/Exergis) | — | Primary | 3.7% / 22.2% / 48.1% | 33.3% / 33.3% / 33.3% |
| [오르비우스](https://wfsim.app/weapons/Orvius) | Throw | Melee | 20% / 5% / 75% | 33.3% / 33.3% / 33.3% |
| [울프 슬레지](https://wfsim.app/weapons/Wolf_Sledge) | Throw | Melee | 51% / 3% / 46% | 33.3% / 33.3% / 33.3% |
| [이븐송](https://wfsim.app/weapons/Evensong) | — | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [자르](https://wfsim.app/weapons/Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [자르](https://wfsim.app/weapons/Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [자블락](https://wfsim.app/weapons/Javlok) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [자블락](https://wfsim.app/weapons/Javlok) | Base | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [조리스](https://wfsim.app/weapons/Xoris) | Throw | Melee | 20% / 34% / 46% | 33.3% / 33.3% / 33.3% |
| [칸타레](https://wfsim.app/weapons/Cantare) | — | Secondary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [캐스타나스](https://wfsim.app/weapons/Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [캐치문](https://wfsim.app/weapons/catchmoon_primary) | — | Primary | 41.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [캐치문](https://wfsim.app/weapons/catchmoon_secondary) | — | Secondary | 36.5% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [컬스타](https://wfsim.app/weapons/Kulstar) | — | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [케스트렐](https://wfsim.app/weapons/Kestrel) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [케스트렐 프라임](https://wfsim.app/weapons/Kestrel_Prime) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [코다 뷰보니코](https://wfsim.app/weapons/Coda_Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [코다 스포로트릭스](https://wfsim.app/weapons/Coda_Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [코다 타이시스](https://wfsim.app/weapons/Coda_Tysis) | — | Secondary | 23.7% / 42.1% / 34.2% | 33.3% / 33.3% / 33.3% |
| [코다 패소시스트](https://wfsim.app/weapons/Coda_Pathocyst) | Throw | Melee | 16.5% / 15.2% / 26.9% | 33.3% / 33.3% / 33.3% |
| [코르테지](https://wfsim.app/weapons/Cortege) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [코린트 프라임](https://wfsim.app/weapons/Corinth_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [콤프렛사](https://wfsim.app/weapons/Kompressa) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [콤프렛사 프라임](https://wfsim.app/weapons/Kompressa_Prime) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [콴타](https://wfsim.app/weapons/Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [콴타 반달](https://wfsim.app/weapons/Quanta_Vandal) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [쿠나이](https://wfsim.app/weapons/Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [쿠나이](https://wfsim.app/weapons/Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [쿠바 드락군](https://wfsim.app/weapons/Kuva_Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [쿠바 브람마](https://wfsim.app/weapons/Kuva_Bramma) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [쿠바 시어](https://wfsim.app/weapons/Kuva_Seer) | — | Secondary | 20% / 52% / 28% | 33.3% / 33.3% / 33.3% |
| [쿠바 아얀가](https://wfsim.app/weapons/Kuva_Ayanga) | — | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [쿠바 자르](https://wfsim.app/weapons/Kuva_Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [쿠바 자르](https://wfsim.app/weapons/Kuva_Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [퀠러](https://wfsim.app/weapons/Quellor) | Alt-Fire | Primary | 42.9% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [타이시스](https://wfsim.app/weapons/Tysis) | — | Secondary | 18.4% / 46.9% / 34.7% | 33.3% / 33.3% / 33.3% |
| [탈론즈](https://wfsim.app/weapons/Talons) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [테넷 데트론](https://wfsim.app/weapons/Tenet_Detron) | Alt-Fire | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [테넷 데트론](https://wfsim.app/weapons/Tenet_Detron) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [테넷 디플로스](https://wfsim.app/weapons/Tenet_Diplos) | Base | Secondary | 40% / 32% / 28% | 33.3% / 33.3% / 33.3% |
| [테넷 스파이렉스](https://wfsim.app/weapons/Tenet_Spirex) | — | Secondary | 33.3% / 16.7% / 0% | 33.3% / 33.3% / 33.3% |
| [테넷 엔보이](https://wfsim.app/weapons/Tenet_Envoy) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [테넷 콴타](https://wfsim.app/weapons/Tenet_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [테넷 테트라](https://wfsim.app/weapons/Tenet_Tetra) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [테넷 테트라](https://wfsim.app/weapons/Tenet_Tetra) | Base | Primary | 22% / 56% / 22% | 33.3% / 33.3% / 33.3% |
| [테넷 페록스](https://wfsim.app/weapons/Tenet_Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [테넷 플링크스](https://wfsim.app/weapons/Tenet_Plinx) | Alt-Fire | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [테트라](https://wfsim.app/weapons/Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [텔로스 볼터](https://wfsim.app/weapons/Telos_Boltor) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [텔로스 볼터](https://wfsim.app/weapons/Telos_Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [텔로스 아크볼토](https://wfsim.app/weapons/Telos_Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [파라시스트](https://wfsim.app/weapons/Paracyst) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [판타즈마](https://wfsim.app/weapons/Phantasma) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [팔코어](https://wfsim.app/weapons/Falcor) | Throw | Melee | 8% / 16% / 32% | 33.3% / 33.3% / 33.3% |
| [패리스](https://wfsim.app/weapons/Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [패리스](https://wfsim.app/weapons/Paris) | Incarnon | Primary | 20.6% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [패리스 프라임](https://wfsim.app/weapons/Paris_Prime) | Base | Primary | 2.5% / 80% / 17.5% | 33.3% / 33.3% / 33.3% |
| [패리스 프라임](https://wfsim.app/weapons/Paris_Prime) | Incarnon | Primary | 19.2% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [패소시스트](https://wfsim.app/weapons/Pathocyst) | Throw | Melee | 17% / 14.9% / 27.1% | 33.3% / 33.3% / 33.3% |
| [페록스](https://wfsim.app/weapons/Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [펜모어](https://wfsim.app/weapons/Phenmor) | Base | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [푸실라이](https://wfsim.app/weapons/Fusilai) | Base | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [푸실라이](https://wfsim.app/weapons/Fusilai) | Semi-Auto | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [프라임 레이저 라이플](https://wfsim.app/weapons/Prime_Laser_Rifle) | — | Companion | 10% / 70% / 20% | 33.3% / 33.3% / 33.3% |
| [프로보시스 세르노스](https://wfsim.app/weapons/Proboscis_Cernos) | — | Primary | 37% / 11% / 52% | 33.3% / 33.3% / 33.3% |
| [프리즈마 고르곤](https://wfsim.app/weapons/Prisma_Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [프리즈마 렌즈](https://wfsim.app/weapons/Prisma_Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [프리즈마 앙스트럼](https://wfsim.app/weapons/Prisma_Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [프리즈마 테트라](https://wfsim.app/weapons/Prisma_Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [할리카르](https://wfsim.app/weapons/Halikar) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [할리카르 레이스](https://wfsim.app/weapons/Halikar_Wraith) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [헬스트럼](https://wfsim.app/weapons/Helstrum) | — | Companion | 55% / 45% / 0% | 33.3% / 33.3% / 33.3% |
| [히가사](https://wfsim.app/weapons/Higasa) | — | Primary | 0% / 60% / 40% | 33.3% / 33.3% / 33.3% |
| [히스트릭스](https://wfsim.app/weapons/Hystrix) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [히스트릭스](https://wfsim.app/weapons/Hystrix) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [히스트릭스](https://wfsim.app/weapons/Hystrix) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [히스트릭스 프라임](https://wfsim.app/weapons/Hystrix_Prime) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [히스트릭스 프라임](https://wfsim.app/weapons/Hystrix_Prime) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [히스트릭스 프라임](https://wfsim.app/weapons/Hystrix_Prime) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [히코우](https://wfsim.app/weapons/Hikou) | — | Secondary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [히코우 프라임](https://wfsim.app/weapons/Hikou_Prime) | — | Secondary | 10% / 85% / 5% | 33.3% / 33.3% / 33.3% |

