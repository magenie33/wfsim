> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/ko/mechanics/special-multishot | Simulator: https://wfsim.app/ko/mechanics/special-multishot#multishot-calculator | Updated: 2026-12-23 | English: https://wfsim.app/mechanics/special-multishot | Reuse: https://wfsim.app/ko/reuse

# 특수 멀티샷과 비대칭 발사체

- **기본 규칙**: 일반 멀티샷은 동일한 타격을 추가하지만(`M×`), **6가지 특수 유형**은 펠릿별 능력치를 바꾸거나 멀티샷을 피해로 환산하거나 무시합니다
- **비대칭 발사체**: **무기 4종의 5개 형태**에서 **`MultiShotProjectileType`**이 `#2+`부터(**[테넷 데트론](https://wfsim.app/weapons/Tenet_Detron)**은 `#11+`부터) 다른 발사체를 사용합니다
- **가장 큰 성능 하락**: **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논의 `#2+`부터 범위 피해가 `140`(`44%/3.4×`)에서 일반 **[래트론](https://wfsim.app/weapons/Latron)**의 `80`(`32%/3.0×`)으로 떨어집니다. **[래트론 레이스](https://wfsim.app/weapons/Latron_Wraith)**는 그대로입니다
- **멀티샷 → 피해**: **[아르뷰셉](https://wfsim.app/weapons/Arbucep)**과 **[본다르](https://wfsim.app/weapons/Vondar)**는 발사체 추가 없이 직격·폭발·지속 피해의 기본값에 `M ÷ 6`을 곱합니다. 상태 이상 판정 횟수는 그대로입니다
- **멀티샷을 무시하는 범위 피해**: **히트스캔 범위 공격 17개 형태**(**[브래튼](https://wfsim.app/weapons/Braton)** / **[버스튼](https://wfsim.app/weapons/Burston)** / **[자일락](https://wfsim.app/weapons/Zylok)** 인카논, **[트럼나](https://wfsim.app/weapons/Trumna)**, **[옵티코어](https://wfsim.app/weapons/Opticor)**)는 멀티샷과 무관하게 **발사당 1회** 폭발합니다
- **실제 판정**: 멀티샷은 탄환별로 처리됩니다. 첫 펠릿이 적을 처치하면 나머지는 시체에 막히고, **두께 꿰뚫기**는 적마다 멀티샷을 다시 판정합니다. 폭발은 10중첩 초과분을 버립니다


> [!TLDR] 한눈에 보기 — 멀티샷이 균일하게 적용되지 않는 이유를 설명하는 5가지 규칙
> * **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime) 인카논의 추가 발사체에는 일반 [래트론](https://wfsim.app/weapons/Latron)의 능력치가 적용됩니다.** 펠릿 `#1`은 프라임의 파동(범위 `140`, 치명타 확률 `44%`, 치명타 배수 `3.4×`, 상태 이상 확률 `30%`)을 발사하지만 **추가 발사체(`#2+`)는 모두 일반 [래트론](https://wfsim.app/weapons/Latron)의 능력치**(범위 `80`, 치명타 확률 `32%`, 치명타 배수 `3.0×`, 상태 이상 확률 `24%`)를 씁니다. 치명타 확률 `+200%`, 치명타 피해 `+120%`일 때 평균 범위 피해는 펠릿 `#1`의 **`38.1%`**에 불과합니다. 이 감소가 없는 **[래트론 레이스](https://wfsim.app/weapons/Latron_Wraith)** 인카논은 같은 조건에서 총 피해 기준 `M = 1.37`, 범위 피해 기준 `M = 1.58`을 넘으면 **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)**을 앞섭니다.
> * **[테넷 데트론](https://wfsim.app/weapons/Tenet_Detron)은 치명타 보너스 유무에 따라 효과가 반대입니다.** 기본 펠릿 10개는 방사능 `26`(`18%` 치명타 확률, `2.0×` 배수, `26–52 m` 감쇠)이지만 모드로 추가한 펠릿(`#11+`)은 일반 **[데트론](https://wfsim.app/weapons/Detron)**의 방사능 `40`(`4%` 치명타 확률, `1.5×` 배수, `13–26 m` 감쇠)을 사용합니다. 주 발사는 치명타 보너스가 없으면 비례 증가량보다 **`+23%`** 더 강하지만 치명타 확률 `+187%`, 치명타 피해 `+110%`, 멀티샷 `+290%`일 때 **`-20.6%`** 손해를 봅니다. **보조 발사인 탄창 일제 사격**은 교체 없이 모든 펠릿이 `18% / 2.0×`를 유지합니다.
> * **아크윙의 [쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler)는 멀티샷에 비례하는 것보다 더 강해집니다(추가 포탄당 `+48.8%`).** 펠릿 `#1`은 `50 + 155 = 205`(`27% / 2.1×`), `#2+`는 `100 + 205 = 305`(`25% / 2.0×`)입니다. 따라서 **프라임드 듀얼 라운즈**(`+110%`)의 실제 피해 배율은 **`2.58×`**로 예상치 `2.10×`를 넘습니다. 반대로 아크윙의 일반 **[그라틀러](https://wfsim.app/weapons/Grattler)**는 손해를 봅니다(`535 → 305`, `-43.0%`).
> * **히트스캔 범위 폭발은 무기고 표시와 달리 멀티샷을 무시합니다.** **[브래튼 프라임](https://wfsim.app/weapons/Braton_Prime)**, **[버스튼 프라임](https://wfsim.app/weapons/Burston_Prime)**, **[자일락 프라임](https://wfsim.app/weapons/Zylok_Prime)** 인카논, **[트럼나 프라임](https://wfsim.app/weapons/Trumna_Prime)**, **[옵티코어 반달](https://wfsim.app/weapons/Opticor_Vandal)** 등 **히트스캔 범위 공격 17개 형태**는 무기고에서 폭발 피해에도 멀티샷이 곱해지지만 실제로는 **발사당 정확히 1회** 폭발합니다. `M = 3.3`에서 **[자일락 프라임](https://wfsim.app/weapons/Zylok_Prime)** 인카논의 총 피해는 **`1.96×`**에 그칩니다(손실 `-40.7%`).
> * **[아르뷰셉](https://wfsim.app/weapons/Arbucep)과 [본다르](https://wfsim.app/weapons/Vondar)는 멀티샷을 연속적인 피해 배율로 바꾸며 상태 이상 판정을 추가하지 않습니다.** 7번째 발사체 없이 직격·폭발·지속 피해의 `Modded Base`에 `M ÷ 6`을 곱합니다. 소수부 확률 판정이 없어 배율이 일정하고 상태 이상 빈도도 그대로입니다.

## 핵심 공식

| 특수 유형 | 실제 계산식 | 적용 범위와 예외 |
| --- | --- | --- |
| **비대칭 `MultiShotProjectileType`** | `Shot = B × D_own + (M - B) × D_ms` (`M ≥ B`) | **무기 4종 / 5개 형태**(**[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논, **[테넷 데트론](https://wfsim.app/weapons/Tenet_Detron)** 주 발사, **[쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler)** 대기권/아크윙, **[그라틀러](https://wfsim.app/weapons/Grattler)** 아크윙). 나머지 **23종**은 능력치가 동일한 효과 전용 복제본 사용 |
| **멀티샷 → 피해** | `Dmg_per_missile = Base × (M ÷ B)` · `SC = unchanged` | **[아르뷰셉](https://wfsim.app/weapons/Arbucep)**(`B = 6`), **[본다르](https://wfsim.app/weapons/Vondar)** 주·보조 발사(`B = 6`). 고정 배율이 지속 피해 기본값까지 적용되며 상태 이상 추가 판정 없음 |
| **히트스캔 범위 공격(`takes_multishot: false`)** | `Shot = M × D_direct + 1 × D_radial` | **히트스캔 범위 공격 17개 형태**(**[브래튼](https://wfsim.app/weapons/Braton)/[버스튼](https://wfsim.app/weapons/Burston)/[자일락](https://wfsim.app/weapons/Zylok)** 인카논, **[트럼나](https://wfsim.app/weapons/Trumna)**, **[옵티코어](https://wfsim.app/weapons/Opticor)**, **[앰배서더](https://wfsim.app/weapons/Ambassador)**, **[바타코어](https://wfsim.app/weapons/Battacor)**) + 투척/보조 공격 **5종** |
| **고정 중앙 빔** | `Beams = 1 + (B - 1) × (1 + MS)` | **[판타즈마](https://wfsim.app/weapons/Phantasma) / [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**(`B = 6`), **[페이지](https://wfsim.app/weapons/Phage)**(`B = 7`). 중앙 빔은 `1×` 고정 |
| **단일 구체** | `Orbs = 1` · `Bodies_per_pulse = floor(3 × M)` · `Blast = 1×` | **[그리모어](https://wfsim.app/weapons/Grimoire)** 보조 발사는 항상 구체 1개를 던집니다. 멀티샷은 파동당 연쇄 대상 수를 늘립니다(연쇄마다 피해 `100%`) |
| **병합 빔 지속 피해** | `Direct × M` · `Status × M` → **`DoT × M²`** (구체 가장자리 `1×`) | 모든 지속형 빔([빔 무기](/ko/mechanics/beam-weapons) 참조). 말단 구체 **31종**은 `1×` 고정 |

---

## 1. 일반 멀티샷과 6가지 특수 유형

기본 멀티샷이 `B`이고 모딩 후 멀티샷이 `M = B × (1 + MS)`인 일반 총기는 다음 규칙을 따릅니다.
* 방아쇠를 당길 때마다 `floor(M)`발이 확정되고 `fract(M)` 확률로 한 발이 더 나갑니다. 예를 들어 `M = 2.3`이면 `2`발이 나갈 확률은 `70%`, `3`발이 나갈 확률은 `30%`입니다.
* 모든 발사체의 **피해, 치명타 확률과 배수, 상태 이상 확률, 피해 감쇠, 범위 폭발**이 동일합니다.

하지만 에볼루션 엔진에는 **일률적인 `M×` 배율을 따르지 않는 여섯 가지 유형**이 있습니다.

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

| 유형 | 엔진 규칙 | 직격 | 폭발 / 확산 | 상태 이상 빈도 | 대표 무기 |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · 비대칭 발사체** | `> B`인 펠릿에 `MultiShotProjectileType` 적용 | 기본 / 추가탄별 판정 | 기본 / 추가탄별 판정 | 기본 / 추가탄별 `SC` | **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)**(인카논), **[테넷 데트론](https://wfsim.app/weapons/Tenet_Detron)**, **[쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler)**, **[그라틀러](https://wfsim.app/weapons/Grattler)** |
| **2 · 멀티샷 → 피해** | `M ÷ B` 고정 배율(`B`발) | `M`에 비례(무작위성 없음) | `M`에 비례(지속 피해 포함) | **`1×` 고정** | **[아르뷰셉](https://wfsim.app/weapons/Arbucep)**, **[본다르](https://wfsim.app/weapons/Vondar)** |
| **3 · 멀티샷 제외 범위 공격** | 범위 피해 / 공격에 `takes_multishot: false` 적용 | `M×` | **발사당 `1×` 고정** | 직격 `M×`, 범위 `1×` | **[브래튼](https://wfsim.app/weapons/Braton) / [버스튼](https://wfsim.app/weapons/Burston) / [자일락](https://wfsim.app/weapons/Zylok)** 인카논, **[트럼나](https://wfsim.app/weapons/Trumna)**, **[옵티코어](https://wfsim.app/weapons/Opticor)**, **[페록스](https://wfsim.app/weapons/Ferrox)** |
| **4 · 고정 중앙 빔** | `1 + (B - 1) × (1 + MS)` | 비례값보다 약간 낮음 | — | 빔 수에 비례(지속 피해 `M²`) | **[판타즈마](https://wfsim.app/weapons/Phantasma) / [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)**, **[페이지](https://wfsim.app/weapons/Phage)** |
| **5 · 단일 구체 / 점액 상한** | 구체 `1`개는 연쇄 증가 / 상한 초과분 소멸 | 개체 `1`개 | 연쇄 `floor(3 × M)`회 / 상한 | 연쇄별 / 상한 적용 | **[그리모어](https://wfsim.app/weapons/Grimoire)** 보조 발사, **[스터그](https://wfsim.app/weapons/Stug) / 인카논** |
| **6 · 병합 빔과 구체** | 같은 대상에 병합, `radius_takes_multishot: false` | `M×`(치명타 판정 1회) | 구체 가장자리 **`1×`** | 직격 지속 피해 **`M²`** | **[토리드](https://wfsim.app/weapons/Torid)** 인카논, **[이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)**, **[보어 프라임](https://wfsim.app/weapons/Boar_Prime)** 인카논 |

---

## 2. 비대칭 멀티샷 발사체(`MultiShotProjectileType`)

Warframe의 발사체 발사 동작(`LotusWeaponProjectileFireBehavior`)에는 발사체를 지정하는 필드가 두 개 있습니다.
* **`projectileType`**은 무기 자체의 `fireIterations`에 해당하는 `1`부터 `B`까지의 발사체를 생성합니다.
* **`MultiShotProjectileType`**은 **멀티샷 보너스로 추가되는 모든 발사체**(`B + 1`부터 `N`까지)를 생성합니다.

이 필드는 왜 있을까요? **플레이어 무기 27종**은 추가 펠릿의 무거운 입자 궤적과 반복음을 없애기 위해 간소화한 `...MS` 복제본을 씁니다. **23종**은 `...MS`의 전투 수치가 기본 발사체와 같습니다. 하지만 **무기 4종(배치 형태 5개)**은 `MultiShotProjectileType`이 **다른 발사체**를 가리킵니다. 대개 프라임이나 적대자 무기의 원형인 일반 무기에서 물려받은 발사체라 추가탄의 **피해, 치명타, 상태 이상 또는 감쇠 수치가 완전히 달라집니다**.


### 래트론 프라임 인카논과 래트론 레이스 인카논 비교

가장 주의할 무기는 **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논입니다.
* **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논은 `projectileType = PrimeLatronIncarnonAltFireWaveProj`, `MultiShotProjectileType = LatronIncAltFireWaveMSProj`을 사용합니다. 후자는 **일반 [래트론](https://wfsim.app/weapons/Latron)**의 파동입니다.
* **[래트론 레이스](https://wfsim.app/weapons/Latron_Wraith)** 인카논은 `MultiShotProjectileType = ""`이므로 **추가 발사체도 모두 레이스의 능력치를 그대로 유지합니다**. 진화 II의 기본 피해 보너스도 `+12`로 프라임의 `+6`보다 높습니다.

| 무기와 발사체 | 직격(충격) | 범위(관통 + 화염) | 치명타 확률 | 치명타 배수 | 상태 이상 확률 | 치명타를 반영한 평균 범위 피해(확률 `+200%` / 배수 `+120%`) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논 — **펠릿 `#1`** | `50` | **`140`** (`70 + 70`) | **`44%`** | **`3.4×`** | **`30%`** | **`1,337.5`** (`100%`) |
| **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논 — **펠릿 `#2+`** | `50` | **`80`** (`40 + 40`, **`-42.9%`**) | **`32%`** | **`3.0×`** | **`24%`** | **`510.1`** (첫 펠릿 `#1`의 **`38.1%`**) |
| **[래트론 레이스](https://wfsim.app/weapons/Latron_Wraith)** 인카논 — **모든 펠릿** | `50` | **`100`** (`50 + 50`) | **`48%`** | **`3.4×`** | **`28%`** | **`1,033.1`** (감소 없음) |
| **[래트론](https://wfsim.app/weapons/Latron)** 인카논 — **모든 펠릿** | `50` | `80` (`40 + 40`) | `32%` | `3.0×` | `24%` | `510.1` |

* **고정 수치 진화는 양쪽에 모두 적용됩니다.** **Riddled Target**(프라임 기본 피해 `+6`)을 선택하면 펠릿 `#1`은 `56 + 146`, 펠릿 `#2+`는 `56 + 86`이 됩니다. **Critical Parallel**(기본 치명타 확률 `+24%`, 기본 치명타 배수 `+0.2×`)은 `#1`을 `68% / 3.6×`로, `#2+`를 `56% / 3.2×`로 높입니다. 치명타 격차는 약간 줄지만 범위 피해 `140` 대 `80`의 차이는 그대로입니다.

#### 계산 예시 — 래트론 프라임과 래트론 레이스 인카논 비교(치명타 확률 +200%, 치명타 피해 +120%)

**크리티컬 딜레이**(치명타 확률 `+200%`)와 **바이탈 센스**(치명타 피해 `+120%`)를 장착한 결과입니다. 기본 피해 진화(프라임 `+6`, 레이스 `+12`)와 레이스의 `+10%` 높은 연사력(`3.67` 대 `3.33`)은 제외했습니다.

| 멀티샷 `M` | **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 범위 | 프라임 실제 배율과 `M` 비교 | **[래트론 레이스](https://wfsim.app/weapons/Latron_Wraith)** 범위 | 프라임 대비 레이스(범위) | 프라임 대비 레이스(발사당 총 피해) |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **`1.0`** (멀티샷 없음 / **프라이머리 어큐이티**) | **`1,337.5`** | `1.00×` | `1,033.1` | `-22.8%` | `-14.6%` |
| **`1.9`** (**스플릿 체임버** `+90%`) | `1,796.6` | `1.34×` (`-29.3%` 손실) | **`1,962.9`** | **`+9.3%`** | **`+15.0%`** |
| **`3.3`** (**갈바나이즈드 체임버** 최대 중첩) | `2,510.7` | **`1.88×`** (`-43.1%` 손실) | **`3,409.3`** | **`+35.8%`** | **`+37.4%`** |

* **발사당 피해 역전 지점**은 총 피해 **`M = 1.37`**, 범위 피해 **`M = 1.58`**입니다. **스플릿 체임버**의 보너스를 전부 받기도 전에 **[래트론 레이스](https://wfsim.app/weapons/Latron_Wraith)**가 **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)**을 앞섭니다. 연사력(`3.67` 대 `3.33`)과 진화 II 피해(`+12` 대 `+6`)까지 고려하면 두 무기의 지속 DPS 차이는 더 커집니다.


### 테넷 데트론의 주 발사와 탄창 일제 사격

**[테넷 데트론](https://wfsim.app/weapons/Tenet_Detron)**은 치명타 보너스에 따라 **멀티샷의 득실이 뒤바뀌는** 대표적인 무기입니다.
* **주 발사**(`fireIterations = 10`)는 `MultiShotProjectileType = .../CorpusHandShotgun/CannonProjectileMS`을 사용합니다(일반 **[데트론](https://wfsim.app/weapons/Detron)**). 펠릿 **`#1–#10`**은 **[테넷 데트론](https://wfsim.app/weapons/Tenet_Detron)**, **`#11+`**는 일반 **[데트론](https://wfsim.app/weapons/Detron)**의 능력치를 씁니다. **기본 방사능 피해는 더 높지만(`40` 대 `26`, `+53.8%`) 치명타는 크게 낮고(`4% / 1.5×` 대 `18% / 2.0×`) 감쇠 거리는 절반입니다(`13–26 m` 대 `26–52 m`).**
* **보조 발사인 탄창 일제 사격**은 `MultiShotProjectileType = ""`이므로 **모든 펠릿이 방사능 `26`, 치명타 확률 `18%`, 치명타 배수 `2.0×`, 상태 이상 확률 `10%`, 감쇠 거리 `26–52 m`를 유지합니다**.
* 생성자 속성 보너스와 모드는 두 종류 모두에 정상 적용됩니다. 생성자 화염 보너스가 `+50%`이면 `#1–#10`의 기본 피해는 `39`, `#11+`는 `60`입니다.

| 발사 방식과 펠릿 | 기본 방사능 | 치명타 확률 | 치명타 배수 | 상태 이상 | 감쇠 거리(최소 피해) | 모딩 전 펠릿당 평균 | 치명타 모딩 후 평균(확률 `+187%` / 피해 `+110%`) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **주 발사 — 펠릿 `#1–#10`** (및 **탄창 일제 사격** 전체) | `26` | **`18%`** | **`2.0×`** | `10%` | `26–52 m` (`18`) | `30.68` | **`68.98`** |
| **주 발사 — 펠릿 `#11+`** (멀티샷) | **`40`** (`+53.8%`) | **`4%`** (`-78%`) | **`1.5×`** | `9%` | **`13–26 m`** (`14`) | **`40.80`** (`+33.0%`) | **`49.87`** (`-27.7%`) |

#### 계산 예시 — 테넷 데트론 치명타 보너스 유무에 따른 비교(멀티샷 +230%, +290%)

* **치명타 보너스 없음**(치명타 확률 `0%` / 치명타 피해 `0%`)
  * 멀티샷 `+230%`이면 펠릿 `33`개(기본 `10`개 + 추가 `23`개)의 주 발사 평균 피해는 `10 × 30.68 + 23 × 40.80 =` **`1,245.2`**입니다. 기본의 `4.06×`로, 탄창 일제 사격의 탄환당 피해 `1,012.4`보다 **`+23.0%`** 높습니다.
* **치명타 보너스 적용**(**프라임드 피스톨 갬빗** `+187%` + **프라임드 타겟 크래커** `+110%`)
  * 멀티샷 `+290%`(**갈바나이즈드 디퓨젼** `+230%` + **리썰 토렌트** `+60%` = 펠릿 `39`개)에서는 **`29`개가 전체 `39`개 중 `74.4%`를 차지하며 치명타 확률 `4%`, 배수 `1.5×`가 적용됩니다**. 주 발사 평균은 `10 × 68.98 + 29 × 49.87 =` **`2,136.1`**(`3.10×`)로 탄창 일제 사격의 `2,690.3`(`3.90×`)보다 **탄환당 `-20.6%`** 낮습니다. `13 m` 밖에서는 더 짧은 감쇠 거리(`13–26 m`) 때문에 손실이 커집니다.


### 쿠바 그라틀러와 그라틀러의 대기권 및 아크윙 비교

두 아크윙 총기는 모두 아크윙용 멀티샷 발사체(`GrattlerWavProjSpaceMS`, 직격 `100` + 폭발 `205`, 치명타 확률 `25%`, 치명타 배수 `2.0×`, 상태 이상 확률 `25%`)를 물려받아 **서로 반대 효과**가 나타납니다.

| 변형과 배치 | 펠릿 `#1`(직격 + 폭발) | 펠릿 `#1` 치명타 / 상태 이상 | 펠릿 `#2+`(직격 + 폭발) | 펠릿 `#2+` 치명타 / 상태 이상 | 비율(`#2+ ÷ #1`) | **프라임드 듀얼 라운즈**(`+110%`, `M = 2.1`) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler)** (대기권) | `140 + 235 = 375` | `27% / 2.0× / 27%` | `140 + 235 = 375` | **`25% / 2.0× / 25%`** | `0.984×` (`-1.6%`) | `2.08×` (거의 선형) |
| **[쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler)** (아크윙) | `50 + 155 = 205` | `27% / 2.1× / 27%` | **`100 + 205 = 305`** (`+48.8%`) | `25% / 2.0× / 25%` | **`1.434×`** (**선형 예상치 초과**) | **`2.58×`** (`+22.7%` 보너스) |
| **[그라틀러](https://wfsim.app/weapons/Grattler)** (아크윙) | `225 + 310 = 535` | `25% / 2.0× / 25%` | **`100 + 205 = 305`** (`-43.0%`) | `25% / 2.0× / 25%` | **`0.570×`** (`-43.0%` 손실) | **`1.63×`** (`-22.5%` 손실) |
| **[그라틀러](https://wfsim.app/weapons/Grattler)** (대기권) | `225 + 310 = 535` | `25% / 2.0× / 25%` | *교체 없음* | *동일* | `1.000×` | `2.10×` (정확히 일치) |

* **아크윙**에서 **[쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler)**의 기본 발사체 피해는 `50 + 155`로 낮지만 `MultiShotProjectileType`은 여전히 `GrattlerWavProjSpaceMS`(`100 + 205`)를 사용합니다. 따라서 **추가 포탄마다 `+43.4%` 더 강합니다**.

### 시청각 효과만 다른 것으로 확인된 `MultiShotProjectileType` 무기 23종

클라이언트 무기 데이터베이스 전체를 확인한 결과 **나머지 플레이어 무기 23종**은 `MultiShotProjectileType`으로 궤적과 소리만 제거하며 **피해, 치명타, 상태 이상, 감쇠 수치가 100% 동일합니다**.
* **주무기(15)**: **[쿠바 브람마](https://wfsim.app/weapons/Kuva_Bramma)**, **[드락군](https://wfsim.app/weapons/Drakgoon)**, **[뮤탈리스트 세르노스](https://wfsim.app/weapons/Mutalist_Cernos)**, **[뷰보니코](https://wfsim.app/weapons/Bubonico)**, **[코다 뷰보니코](https://wfsim.app/weapons/Coda_Bubonico)**, **[파라시스트](https://wfsim.app/weapons/Paracyst)**, **[바스무](https://wfsim.app/weapons/Basmu)**, **[세두](https://wfsim.app/weapons/Shedu)**, **[나타루크](https://wfsim.app/weapons/Nataruk)** (차지), **[알터녹스](https://wfsim.app/weapons/Alternox)**, **[알터녹스 프라임](https://wfsim.app/weapons/Alternox_Prime)**, **[팬서라 프라임](https://wfsim.app/weapons/Panthera_Prime)**, **[판타즈마](https://wfsim.app/weapons/Phantasma)** (보조 발사), **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)** (보조 발사), **[래트론](https://wfsim.app/weapons/Latron)** (인카논).
* **보조 무기(8)**: **[데트론](https://wfsim.app/weapons/Detron)**, **[마라 데트론](https://wfsim.app/weapons/Mara_Detron)**, **[컬스타](https://wfsim.app/weapons/Kulstar)**, **[히스트릭스](https://wfsim.app/weapons/Hystrix)** (가시 4종 모두), **[히스트릭스 프라임](https://wfsim.app/weapons/Hystrix_Prime)** (가시 4종 모두), **[콤프렛사](https://wfsim.app/weapons/Kompressa)**, **[콤프렛사 프라임](https://wfsim.app/weapons/Kompressa_Prime)**, **[레이텀](https://wfsim.app/weapons/Laetum)** (인카논).

이 목록의 무기는 추가 발사체에 **숨겨진 능력치 불이익이 없습니다**.

---

## 3. 멀티샷의 피해 환산(`아르뷰셉`과 `본다르`)

**[아르뷰셉](https://wfsim.app/weapons/Arbucep)**(`B = 6`, 폭발·부식·가스·자성·방사능·바이러스 속성이 각각 고정된 미사일 여섯 발)과 **[본다르](https://wfsim.app/weapons/Vondar)**(`B = 6`, 주 발사 산탄 파동과 보조 발사 유도탄 일제 사격 모두)는 `multishot_adds_damage: true`을 사용합니다.

```text
발사체 수 = B (항상 6발, 7발 이상 발사하지 않음)
발사체당 피해 배율 = M ÷ B = 1 + MS%   (확률 판정 없는 정확한 연속 배율)
직격·폭발·지속 피해의 Modded Base × (1 + MS%)
미사일당 상태 이상 확률 = 변화 없음 (1×, M을 곱하지 않음)
```

1. **소수부 확률 판정 없음** — 멀티샷 `+110%`(`M = 12.6`)에서 일반 6펠릿 무기는 `12`개(`40%`) 또는 `13`개(`60%`)를 발사합니다. **[아르뷰셉](https://wfsim.app/weapons/Arbucep)**은 미사일 `6`발을 발사하고 각 미사일에 정확히 **`2.10×`**를 적용합니다.
2. **지속 피해의 기본값(`Modded Base`)에도 적용** — **[아르뷰셉](https://wfsim.app/weapons/Arbucep)** 실측(멀티샷 `+110%`, 가스 약점 `×1.5`)에서 가스 미사일 폭발 피해는 `228 × 1.5 = 342`에서 `228 × 2.1 × 1.5 =` **`718`**로 증가했습니다. 가스 지속 피해도 틱당 `0.5 × (228 × 2.1 + 1) × 1.5 =` **`360`**으로 올라 기본값에 `2.1×`가 온전히 적용됨을 확인했습니다.
3. **상태 이상 판정과 명중 횟수 기반 발동은 추가되지 않습니다.** 빔 무기는 병합 틱의 기본 피해와 상태 이상 확률이 함께 올라 지속 피해가 `M²`에 비례합니다. **[아르뷰셉](https://wfsim.app/weapons/Arbucep)**과 **[본다르](https://wfsim.app/weapons/Vondar)**는 미사일당 상태 이상 확률이 각각 `34.9%`와 `11%`로 고정됩니다. 멀티샷은 직격과 지속 피해를 **선형으로(`1 + MS%`)** 늘리며 상태 이상 중첩이나 **[본다르](https://wfsim.app/weapons/Vondar)**의 보조 발사 게이지(18회 명중)처럼 명중 횟수에 따라 충전되는 게이지의 충전 속도에는 영향이 없습니다.

---

## 4. 멀티샷을 무시하는 폭발과 공격(`takes_multishot: false`)

### 히트스캔 범위 공격은 발사당 1회 폭발

근접 무기를 제외한 **히트스캔 범위 공격 17개 형태**에서 직격 광선은 멀티샷(`M×`)에 비례하지만 **범위 폭발은 발사당 정확히 한 번(`1×`)** 발생합니다. 무기고 설명에는 범위 피해에도 `M`이 잘못 곱해져 표시됩니다.

```text
실제 발사당 기대 피해 = M × D_direct + 1 × D_radial
멀티샷 효율 = (M × D_direct + D_radial) ÷ (M × (D_direct + D_radial))
```

| 무기군(17개 형태) | 기본 직격 | 기본 범위(발사당 `1×`) | 반경 | 명목 배율 `M = 3.3` | **`M = 3.3` 실제 배율** | 효율 손실 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[자일락 프라임](https://wfsim.app/weapons/Zylok_Prime)** (인카논) · **[자일락](https://wfsim.app/weapons/Zylok)** (인카논) | `500` · `400` | **`700`** · **`600`** | `6.0 m` | `3.30×` | **`1.96×`** · **`1.92×`** | **`-40.7%`** · **`-41.8%`** |
| **[브래튼](https://wfsim.app/weapons/Braton)** / **[MK1-브래튼](https://wfsim.app/weapons/MK1-Braton)** / **[브래튼 프라임](https://wfsim.app/weapons/Braton_Prime)** / **[브래튼 반달](https://wfsim.app/weapons/Braton_Vandal)** (인카논) | `50`–`70` | **`50`–`70`** (`50%` 비중) | `3.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[버스튼](https://wfsim.app/weapons/Burston)** / **[버스튼 프라임](https://wfsim.app/weapons/Burston_Prime)** (인카논) | `3` · `13` | **`3` · `13`** (`50%` 비중) | `2.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[바타코어](https://wfsim.app/weapons/Battacor)** (차지) | `624` | **`624`** (`50%` 비중) | `3.4 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[앰배서더](https://wfsim.app/weapons/Ambassador)** (차지) | `600` | **`800`** (`57%` 비중) | `6.0 m` | `3.30×` | **`1.99×`** | **`-39.8%`** |
| **[트럼나](https://wfsim.app/weapons/Trumna)** / **[트럼나 프라임](https://wfsim.app/weapons/Trumna_Prime)** (주 발사) | `82` · `85` | **`50`** | `1.6 m` | `3.30×` | **`2.43×`–`2.45×`** | **`-25.8%`** |
| **[옵티코어](https://wfsim.app/weapons/Opticor)** / **[옵티코어 반달](https://wfsim.app/weapons/Opticor_Vandal)** (차지 및 즉발) | `1000` · `400` | **`400` · `200`** | `6.0` / `4.6 m` | `3.30×` | **`2.64×` · `2.53×`** | **`-20.0%`–`-23.2%`** |

* **게임 내 실측** — **[브래튼 프라임](https://wfsim.app/weapons/Braton_Prime)** 인카논은 `M = 2.5`에서 가장 짧은 두 발 점사로 직격 펠릿 약 `5`개와 **정확히 `2`회의 폭발**을 냅니다. 펠릿당 1회가 아니라 발사당 1회입니다.

### 멀티샷이 적용되지 않는 투척·특수 공격과 빔 구체

1. **공격 전체에 `takes_multishot: false`가 적용되는 5종** — **[페록스](https://wfsim.app/weapons/Ferrox)**, **[테넷 페록스](https://wfsim.app/weapons/Tenet_Ferrox)**, **[스커지](https://wfsim.app/weapons/Scourge)**, **[스커지 프라임](https://wfsim.app/weapons/Scourge_Prime)**의 투척과 **[엔카우스](https://wfsim.app/weapons/Enkaus)**의 보조 발사는 멀티샷을 완전히 무시합니다. 멀티샷 모드의 투창 및 보조 발사 피해 증가량은 `0%`입니다.
2. **빔 말단 구체 31종(`radius_takes_multishot: false`)** — **[토리드](https://wfsim.app/weapons/Torid)** 인카논(반경 `2.3 m`), **[이그니스 레이스](https://wfsim.app/weapons/Ignis_Wraith)**, **[보어 프라임](https://wfsim.app/weapons/Boar_Prime)** 인카논, **[글랙시온 반달](https://wfsim.app/weapons/Glaxion_Vandal)**, **[게이즈](https://wfsim.app/weapons/gaze_primary)**(주무기), **[카타볼리스트](https://wfsim.app/weapons/Catabolyst)** 등 말단에 범위 피해가 있는 지속형 빔은 직격 대상에게만 병합 멀티샷 `M`이 적용됩니다. 구체 가장자리에만 맞은 적과 그 적에서 시작한 연쇄는 **`1×`**로 고정됩니다. 자세한 규칙은 [빔 무기](/ko/mechanics/beam-weapons)를 참조하세요.

---

## 5. 비례하지 않는 증가량 — 중앙 빔, 단일 구체, 점액 중첩 상한

### 멀티샷에서 제외되는 중앙 빔(`판타즈마`와 `페이지`)

다중 빔 산탄총은 **중앙 빔 1개**를 고정하고 바깥쪽 빔에만 멀티샷을 적용합니다.

```text
실제 빔 수 = 1 + (B - 1) × (1 + MS%)
```

| 무기 | 기본 `B`(외곽 + 중앙) | 멀티샷 `+120%`(`2.2×`) | 선형 예상치 | 멀티샷 `+230%`(`3.3×`) | 선형 예상치 |
| --- | :---: | :---: | :---: | :---: | :---: |
| **[판타즈마](https://wfsim.app/weapons/Phantasma)** / **[판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime)** | `6` (`5 + 1`) | **`12.0`** (`2.00×`) | `13.2` (`-9.1%`) | **`17.5`** (`2.92×`) | `19.8` (`-11.6%`) |
| **[페이지](https://wfsim.app/weapons/Phage)** | `7` (`6 + 1`) | **`14.2`** (`2.03×`) | `15.4` (`-7.8%`) | **`20.8`** (`2.97×`) | `23.1` (`-10.0%`) |

중앙 빔이 고정되어 실제 빔 수는 단순 계산값 `B × (1 + MS)`보다 `8–12%` 적습니다. 지속형 빔은 여전히 `12.0`개든 `17.5`개든 모두 1틱으로 병합되며 지속 피해는 `M²`에 비례합니다.

### 단일 구체의 멀티샷을 연쇄 수로 환산(`그리모어` 보조 발사)

**[그리모어](https://wfsim.app/weapons/Grimoire)** 보조 발사는 항상 **구체 1개**만 던지며 2개 이상은 나오지 않습니다. `6 s` 후 **전기 피해 `200`의 폭발이 1회** 발생하며 멀티샷을 무시합니다(`takes_multishot: false`). 멀티샷은 `1 s`마다 발생하는 파동에 맞는 적 수를 늘립니다. 구체의 첫 대상도 포함하며 연쇄마다 감쇠 없이 피해 `100%`를 줍니다.

```text
파동당 명중 대상 수 = floor(3 × M)
```

| 멀티샷 `M` | `1.0` | `1.6` | `2.1` | `2.7` | `3.6` | `3.9` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **파동당 명중 대상 수(실측)** | **`3`** | **`4`** | **`6`** | **`8`** | **`10`** | **`11`** |

* **단일 대상**에게는 **[그리모어](https://wfsim.app/weapons/Grimoire)** 보조 발사 구체가 파동마다 그 적 1명만 한 번 맞히므로 멀티샷의 피해 증가량은 `0%`입니다. **적 무리**에서는 멀티샷 `+1.0`마다 초당 전기 타격 `3`회가 추가됩니다. 각 타격은 감쇠 없이 전기 피해 `280`를 주고 전기 상태 이상을 강제로 발동해 서책 기원 모드의 중첩 속도도 비례해 오릅니다.

### 점액 중첩 초과분 소멸과 폭발 대기(`스터그`와 `스터그` 인카논)

**[스터그](https://wfsim.app/weapons/Stug)**(최대 `10`중첩)와 **[스터그](https://wfsim.app/weapons/Stug)** 인카논(최대 `5`중첩)은 멀티샷 발사체가 명중하면 부착된 점액 하나로 합쳐집니다. 한 번에 상한을 넘겨도(일반 `M > 10`, 인카논 `M > 5`) **초과분은 사라지고 즉시 폭발하지 않습니다**. 처음부터 가득 찬 점액도 도화선 시간 `1.5 s`가 모두 지나야 폭발합니다.

---

## 6. 전투 중 판정 규칙

### 탄환 단위로 처리되는 멀티샷과 시체 차단, 두께 꿰뚫기

게임 내 실측으로 대상 사망, 점사, **두께 꿰뚫기**와 멀티샷의 상호작용을 확인했습니다.
1. **죽은 적이 해당 탄환의 나머지 펠릿을 막습니다.** 한 탄환의 멀티샷 타격은 같은 궤적을 따라 순차적으로 처리됩니다. 펠릿 `#1`이 적을 처치하면 같은 탄환의 펠릿 `#2..N`은 쓰러지는 적에게 막혀 뒤의 적에게 닿지 않습니다. 다만 펠릿 `#1`의 범위 폭발은 주변의 살아 있는 적도 맞힙니다.
2. **시체 차단 판정에서는 점사 전체를 한 발로 봅니다.** **[버스튼](https://wfsim.app/weapons/Burston)**으로 맨 앞의 체력 1인 적에게 3점사를 하면 **두께 꿰뚫기**가 없는 한 탄약 3발을 쓰고 맨 앞의 적만 처치합니다.
3. **두께 꿰뚫기는 관통하는 적마다 멀티샷을 다시 판정합니다.** 탄환이 적 A를 뚫고 적 B에 닿으면 B에 대한 멀티샷 수와 치명타, 상태 이상을 독립적으로 판정합니다. 앞의 시체도 관통탄을 막지 못합니다.

### 멀티샷이 높을 때 폭발 초과 중첩 소멸

**[보어 프라임](https://wfsim.app/weapons/Boar_Prime)**이 한 프레임에 펠릿 `17+`개를 발사하는 경우처럼 한 발의 타격을 처리하던 중 대상의 **폭발 상태 이상이 10중첩**에 도달하면 다음 규칙이 적용됩니다.
* 10번째 중첩에서 반경 `5 m`의 폭발이 일어나며 **같은 발사에서 남은 폭발 상태 이상은 모두 버립니다**. 새 중첩을 쌓지 않아 남는 중첩은 `0`입니다.
* **아케인은 여전히 발동합니다.** 버려진 폭발 상태 이상도 아이콘이 표시되고 **캐스케디아 임파워드**처럼 상태 이상마다 발동하는 아케인을 작동시킵니다. 16회 중 10회만 폭발에 쓰여도 고정 피해는 16회 발생합니다.

### 진화 멀티샷의 계산 단계 — 기본값, 합산, 추가 탄약 소모

인카논 진화의 멀티샷 보너스는 종류에 따라 계산 단계가 다릅니다.

| 적용 방식 | 공식 | 대표 진화 | 증가 방식 |
| --- | --- | --- | --- |
| **기본 멀티샷 고정 증가** | `(B + ΔB) × (1 + MS_mods)` | **[브롱코](https://wfsim.app/weapons/Bronco) / [브롱코 프라임](https://wfsim.app/weapons/Bronco_Prime)** (*Rain of Lead*) | 증가분에 모든 멀티샷 모드의 배율이 적용됨 |
| **모드와 합산** | `B × (1 + MS_mods + ΔMS)` | **[세스트라](https://wfsim.app/weapons/Cestra)** (*Fortress Salvo*), **[래트론](https://wfsim.app/weapons/Latron)** (*Riddled Target*), **[스트런](https://wfsim.app/weapons/Strun)** (*Blazing Barrel*) | 멀티샷 모드의 보너스와 직접 합산 |
| **모드 적용 후 고정 증가** | `B × (1 + MS_mods) + ΔFlat` | **[토리드](https://wfsim.app/weapons/Torid)** (*Final Fusillade* 마지막 탄환 `+3`), **[퓨리스](https://wfsim.app/weapons/Furis)** (*Stormburst* 중첩당 `+0.4`) | 멀티샷 모드 적용 후 더해지므로 모드에 의해 증폭되거나 희석되지 않음 |
| **탄약 소모형 멀티샷** | 피해 보너스는 **추가 펠릿 `M - B`에만** 적용 | **[토리드](https://wfsim.app/weapons/Torid)** (*Plentiful Mayhem*), **[브래튼](https://wfsim.app/weapons/Braton)** (*Munitions Grit*) | `M = B`일 때 기여도는 `0%`. 추가 펠릿은 탄약/충전량을 더 소모하며 빔은 `(M - 1)` 부분만 강화 |

---

## 7. 흔한 오해와 실제 판정

> [!MYTH]
> **Myth**: 멀티샷과 무관하게 항상 [래트론 프라임](https://wfsim.app/weapons/Latron_Prime) 인카논이 [래트론 레이스](https://wfsim.app/weapons/Latron_Wraith) 인카논보다 강하다.
> **Reality**: **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논의 모든 추가 발사체(`#2+`)는 일반 **[래트론](https://wfsim.app/weapons/Latron)**의 능력치(범위 `80`, 치명타 확률 `32%`, 배수 `3.0×`, 상태 이상 확률 `24%`)를 사용합니다. 치명타 확률 `+200%`, 치명타 피해 `+120%`일 때 평균 범위 피해가 첫 펠릿 대비 `38.1%`에 그칩니다(기준 펠릿 `#1`). **[래트론 레이스](https://wfsim.app/weapons/Latron_Wraith)**는 감소가 없고 진화 II 기본 피해 보너스도 더 큽니다(`+12` 대 `+6`). `M = 1.6`을 넘으면 **[래트론 레이스](https://wfsim.app/weapons/Latron_Wraith)**가 **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)**을 앞섭니다(발사당 범위 피해 `+35.8%`, `M = 3.3` 기준).

> [!MYTH]
> **Myth**: `MultiShotProjectileType`이 있는 무기는 모두 멀티샷 발사체가 약해진다.
> **Reality**: `MultiShotProjectileType`을 쓰는 **플레이어 무기 27종** 중 **23종**(**[쿠바 브람마](https://wfsim.app/weapons/Kuva_Bramma)**, **[레이텀](https://wfsim.app/weapons/Laetum)**, **[뷰보니코](https://wfsim.app/weapons/Bubonico)**, **[코다 뷰보니코](https://wfsim.app/weapons/Coda_Bubonico)**, **[콤프렛사 프라임](https://wfsim.app/weapons/Kompressa_Prime)**, **[나타루크](https://wfsim.app/weapons/Nataruk)**, **[세두](https://wfsim.app/weapons/Shedu)**, **[마라 데트론](https://wfsim.app/weapons/Mara_Detron)** 등)은 시청각 효과만 바꾼 복제본으로 **전투 수치가 100% 동일합니다**. **무기 4종 / 5개 형태**만 다르며 **[쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler)(아크윙)**의 추가 포탄은 오히려 **`+43.4%` 더 강합니다**.

> [!MYTH]
> **Myth**: [테넷 데트론](https://wfsim.app/weapons/Tenet_Detron)의 멀티샷 버그는 항상 피해를 낮춘다.
> **Reality**: 추가 펠릿(`#11+`)은 **기본 방사능 `40`**(기본 펠릿의 `26` 대비 `+53.8%`)을 얻는 대신 치명타 확률 `4%`, 배수 `1.5×`, 감쇠 거리 `13–26 m`가 적용됩니다. `13 m` 이내에서 치명타 보너스가 없으면 주 발사 피해가 선형 예상치보다 **`+23%`** 높습니다. 치명타 확률 `+187%`, 치명타 피해 `+110%`일 때는 펠릿 교체가 없는 보조 발사인 **탄창 일제 사격**과 비교해 주 발사 피해가 **`-20.6%`** 낮습니다.

> [!MYTH]
> **Myth**: 무기고에 표시된 [브래튼](https://wfsim.app/weapons/Braton) / [버스튼](https://wfsim.app/weapons/Burston) / [자일락](https://wfsim.app/weapons/Zylok) 인카논의 폭발 피해는 멀티샷을 정확히 반영한다.
> **Reality**: 무기고의 표시 배율과 무관하게 **히트스캔 범위 공격 17개 형태**는 모두 **발사당 정확히 1회** 폭발합니다(`takes_multishot: false`).

> [!MYTH]
> **Myth**: 멀티샷은 [아르뷰셉](https://wfsim.app/weapons/Arbucep)의 상태 이상 횟수나 [그리모어](https://wfsim.app/weapons/Grimoire)의 구체 수를 늘린다.
> **Reality**: **[아르뷰셉](https://wfsim.app/weapons/Arbucep)**과 **[본다르](https://wfsim.app/weapons/Vondar)**는 고정된 미사일 6발에 멀티샷을 정확한 `(1 + MS%)` 피해 배율로 적용합니다. 지속 피해 기본값에도 적용되며 상태 이상 빈도 증가량은 `0%`입니다. **[그리모어](https://wfsim.app/weapons/Grimoire)**는 항상 **구체 1개**를 던지고 멀티샷을 파동당 연쇄 대상 **`floor(3 × M)`명**으로 환산합니다.

> [!MYTH]
> **Myth**: 단일 대상 총기의 멀티샷이 높으면 적을 처치한 뒤 남는 펠릿이 자동으로 뒤의 적에게 맞는다.
> **Reality**: 멀티샷은 탄환 단위로 처리됩니다. 펠릿 `#1`이 적을 처치하면 그 탄환의 나머지 펠릿은 시체에 막힙니다. 뒤의 적을 맞히려면 관통한 적마다 멀티샷을 다시 판정하는 **두께 꿰뚫기**나 범위 폭발이 필요합니다.

---

## 8. 핵심 요약

| 질문 | 답변 |
| --- | --- |
| 추가 발사체의 능력치가 달라지는 무기는? | **무기 4종 / 5개 형태**뿐입니다. **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논(약화), **[테넷 데트론](https://wfsim.app/weapons/Tenet_Detron)** 주 발사(기본 피해 증가, 치명타 급감, 감쇠 거리 단축), **[쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler)** 대기권(치명타·상태 이상 확률 `-2%`)과 아크윙(**기본 피해 `+48.8%`**), **[그라틀러](https://wfsim.app/weapons/Grattler)** 아크윙(`-43%` 약화)입니다. |
| 갈바나이즈드 체임버 장착 시 **[래트론 레이스](https://wfsim.app/weapons/Latron_Wraith)** 인카논이 **[래트론 프라임](https://wfsim.app/weapons/Latron_Prime)** 인카논을 앞서는 이유는? | 프라임은 펠릿 `#2+`부터 일반 **[래트론](https://wfsim.app/weapons/Latron)**(범위 `80`, `32%/3.0×`)으로 바뀌지만 레이스는 모든 발사체가 범위 `100`과 `48%/3.4×`를 유지합니다. |
| **[테넷 데트론](https://wfsim.app/weapons/Tenet_Detron)**의 보조 발사인 **탄창 일제 사격**은 주 발사와 어떻게 다른가요? | **탄창 일제 사격**은 `MultiShotProjectileType=""`이므로 펠릿의 `100%`가 방사능 `26`, 치명타 확률 `18%`, 배수 `2.0×`, 감쇠 거리 `26–52 m`를 유지합니다. 주 발사는 펠릿 `#11+`부터 방사능 `40`, 치명타 확률 `4%`, 배수 `1.5×`, 감쇠 거리 `13–26 m`로 바뀝니다. |
| 멀티샷이 **[아르뷰셉](https://wfsim.app/weapons/Arbucep)**과 **[본다르](https://wfsim.app/weapons/Vondar)**의 지속 피해를 높이나요? | **네.** `(1 + MS%)` 배율이 직격, 폭발, 지속 피해의 `Modded Base`에 적용됩니다. 배율은 일정하며 상태 이상 추가 판정은 없습니다. |
| **[브래튼](https://wfsim.app/weapons/Braton) / [버스튼](https://wfsim.app/weapons/Burston) / [자일락](https://wfsim.app/weapons/Zylok)** 인카논에서 멀티샷 효율이 35–41% 떨어지는 이유는? | 무기고 표시와 달리 히트스캔 범위 폭발은 **`takes_multishot: false`**로 발사당 항상 1회만 발생합니다. |
| **[판타즈마](https://wfsim.app/weapons/Phantasma) / [페이지](https://wfsim.app/weapons/Phage)**와 **[그리모어](https://wfsim.app/weapons/Grimoire)** 보조 발사의 멀티샷 차이는? | **[판타즈마](https://wfsim.app/weapons/Phantasma)** / **[페이지](https://wfsim.app/weapons/Phage)**는 중앙 빔을 고정합니다(`1 + (B - 1) × (1 + MS)`). **[그리모어](https://wfsim.app/weapons/Grimoire)**는 구체 1개를 유지하고 파동당 연쇄 명중 수를 **`floor(3 × M)`**으로 늘립니다. |
| **[쿠바 브람마](https://wfsim.app/weapons/Kuva_Bramma)**, **[레이텀](https://wfsim.app/weapons/Laetum)**, **[콤프렛사 프라임](https://wfsim.app/weapons/Kompressa_Prime)**, **[코다 뷰보니코](https://wfsim.app/weapons/Coda_Bubonico)**의 추가 발사체도 약해지나요? | **아니요.** `MultiShotProjectileType`을 쓰는 나머지 23종은 효과만 간소화하며 전투 수치는 100% 동일합니다. |

## Appendix: Complete Special Multishot & VFX-Clone Weapon Index

### Asymmetric MultiShotProjectileType (4 Weapons / 5 Forms) (5)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [래트론 프라임](https://wfsim.app/weapons/Latron_Prime) | Incarnon Form | Pellet #1: 50+140, 44%/3.4×/30% → #2+: 50+80 (-42.9% AoE), 32%/3.0×/24% |
| [테넷 데트론](https://wfsim.app/weapons/Tenet_Detron) | Primary Fire | Pellets #1–#10: 26 Rad, 18%/2.0×, 26–52 m → #11+: 40 Rad (+53.8%), 4%/1.5×, 13–26 m (Mag Burst unaffected) |
| [쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler) | Atmosphere | Pellet #1: 27% CC / 27% SC → #2+: 25% CC / 25% SC (same 140+235 damage) |
| [쿠바 그라틀러](https://wfsim.app/weapons/Kuva_Grattler) | Archwing | Pellet #1: 50+155 (27%/2.1×) → #2+: 100+205 (+48.8% base!, 25%/2.0×) |
| [그라틀러](https://wfsim.app/weapons/Grattler) | Archwing | Pellet #1: 225+310 → #2+: 100+205 (-43.0% base; Atmosphere unaffected) |

### Multishot-to-Damage Conversion (2 Weapons) (2)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [아르뷰셉](https://wfsim.app/weapons/Arbucep) | Atmosphere & Archwing | Fixed 6 missiles; exact (1+MS) multiplier on direct, explosion & DoT base; 1× status frequency |
| [본다르](https://wfsim.app/weapons/Vondar) | Primary & Alt-Fire | Fixed 6 projectiles; exact (1+MS) multiplier on direct & DoT base; 1× status frequency & gauge hits |

### No-Multishot Explosions & Attacks — takes_multishot: false (19)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [자일락 프라임](https://wfsim.app/weapons/Zylok_Prime) | Incarnon Form | 500 direct (M×) + 700 Heat blast (fixed 1× / pull; -40.7% eff. at M=3.3) |
| [자일락](https://wfsim.app/weapons/Zylok) | Incarnon Form | 400 direct (M×) + 600 Heat blast (fixed 1× / pull) |
| [브래튼 프라임](https://wfsim.app/weapons/Braton_Prime) | Incarnon Form | 70 direct (M×) + 70 Heat blast (fixed 1× / pull, M41 calibrated) |
| [브래튼 반달](https://wfsim.app/weapons/Braton_Vandal) | Incarnon Form | 65 direct (M×) + 65 Heat blast (fixed 1× / pull) |
| [브래튼](https://wfsim.app/weapons/Braton) | Incarnon Form | 50 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [MK1-브래튼](https://wfsim.app/weapons/MK1-Braton) | Incarnon Form | 50 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [버스튼 프라임](https://wfsim.app/weapons/Burston_Prime) | Incarnon Form | 13 direct (M×) + 13 Heat blast (fixed 1× / pull) |
| [버스튼](https://wfsim.app/weapons/Burston) | Incarnon Form | 3 direct (M×) + 3 Heat blast (fixed 1× / pull) |
| [트럼나 프라임](https://wfsim.app/weapons/Trumna_Prime) | Primary Fire | 85 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [트럼나](https://wfsim.app/weapons/Trumna) | Primary Fire | 82 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [옵티코어 반달](https://wfsim.app/weapons/Opticor_Vandal) | Charged & Quick | 400/160 direct (M×) + 200/80 Magnetic blast (fixed 1× / pull) |
| [옵티코어](https://wfsim.app/weapons/Opticor) | Charged & Quick | 1000/400 direct (M×) + 400/160 Magnetic blast (fixed 1× / pull) |
| [앰배서더](https://wfsim.app/weapons/Ambassador) | Charged Shot | 600 direct (M×) + 800 Electricity blast (fixed 1× / pull) |
| [바타코어](https://wfsim.app/weapons/Battacor) | Charged Shot | 624 direct (M×) + 624 Radiation blast (fixed 1× / pull) |
| [페록스](https://wfsim.app/weapons/Ferrox) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [테넷 페록스](https://wfsim.app/weapons/Tenet_Ferrox) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [스커지](https://wfsim.app/weapons/Scourge) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [스커지 프라임](https://wfsim.app/weapons/Scourge_Prime) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [엔카우스](https://wfsim.app/weapons/Enkaus) | Alt-Fire | Whole alt-fire attack & radial ignore multishot |

### Unscaled Center Beam, Single Orb & Blob Caps (5)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime) | Primary Beam | Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS) |
| [판타즈마](https://wfsim.app/weapons/Phantasma) | Primary Beam | Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS) |
| [페이지](https://wfsim.app/weapons/Phage) | Primary Beam | Center 1 beam fixed; 6 outer beams scale: 1 + 6 × (1 + MS) |
| [그리모어](https://wfsim.app/weapons/Grimoire) | Alt-Fire Orb | Always 1 orb & 1× final blast; pulse chains to floor(3 × M) bodies at 100% damage |
| [스터그](https://wfsim.app/weapons/Stug) | Base & Incarnon | Single-pull stacks past cap (10 base / 5 Incarnon) are discarded and wait 1.5 s fuse |

### Verified VFX-Only MultiShotProjectileType Clones (23 Weapons — Identical Stats) (23)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [쿠바 브람마](https://wfsim.app/weapons/Kuva_Bramma) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [드락군](https://wfsim.app/weapons/Drakgoon) | Primary & Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [뮤탈리스트 세르노스](https://wfsim.app/weapons/Mutalist_Cernos) | Primary & Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [뷰보니코](https://wfsim.app/weapons/Bubonico) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [코다 뷰보니코](https://wfsim.app/weapons/Coda_Bubonico) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [파라시스트](https://wfsim.app/weapons/Paracyst) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [바스무](https://wfsim.app/weapons/Basmu) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [세두](https://wfsim.app/weapons/Shedu) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [나타루크](https://wfsim.app/weapons/Nataruk) | Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [알터녹스](https://wfsim.app/weapons/Alternox) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [알터녹스 프라임](https://wfsim.app/weapons/Alternox_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [팬서라 프라임](https://wfsim.app/weapons/Panthera_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [판타즈마](https://wfsim.app/weapons/Phantasma) | Alt-Fire | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [판타즈마 프라임](https://wfsim.app/weapons/Phantasma_Prime) | Alt-Fire | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [래트론](https://wfsim.app/weapons/Latron) | Incarnon Form | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [데트론](https://wfsim.app/weapons/Detron) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [마라 데트론](https://wfsim.app/weapons/Mara_Detron) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [컬스타](https://wfsim.app/weapons/Kulstar) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [히스트릭스](https://wfsim.app/weapons/Hystrix) | All 4 Quills | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [히스트릭스 프라임](https://wfsim.app/weapons/Hystrix_Prime) | All 4 Quills | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [콤프렛사](https://wfsim.app/weapons/Kompressa) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [콤프렛사 프라임](https://wfsim.app/weapons/Kompressa_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [레이텀](https://wfsim.app/weapons/Laetum) | Incarnon Form | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |

