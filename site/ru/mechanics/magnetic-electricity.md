> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/ru/mechanics/magnetic-electricity | Simulator: https://wfsim.app/ru/mechanics/magnetic-electricity#magnetic-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/magnetic-electricity | Reuse: https://wfsim.app/ru/reuse

# Статусы Магнита и Электричества

- **Рассмотренные стихии**: **Магнит** (Холод + Электричество) · **Электричество** (базовая) · **Газ** (общая модель радиального пула)
- **Таймер Электричества / Газа**: **0 с** мгновенный первый тик (`t = 0..5 с`, **6 тиков**), объединённый тик с **независимыми таймерами по 6 с** (без обновления)
- **Магнит до пробоя**: **+100%** на 1 стаке, `+25%`/стак до **+325%** (`4.25×`) на 10 стаках по Щитам и Сверхзащите
- **База пробоя Магнита**: `Q = МаксПул × 0.5% × N`, нормализация `÷ (1 + max(W, 0) × V) × A` (**ниже `W` = выше урон**)
- **Масштабирование урона статуса**: **Квадратичное `S²`** на принудительном DoT Электричества от пробоя Магнита (действует на Этапе 1 и снова на Этапе 2)
- **Якорь головы `L`**: Последний стак Электричества / Газа задаёт **`L = 1 + БонусГоловы%`** и зачёт убийства в голову для **всего пула**


> [!TLDR] Кратко — 5 основных правил действия статусов Магнит и Электричество
> * **Пробой Щитов/Сверхзащиты под Магнитом порождает Электричество**: Пробой с `N` стаками Магнита вызывает разовый электрический пакет пробоя *плюс* принудительно добавляет 1 обычный стак Электричества в общий пул цели — используя **только моды оружия, совершившего пробой** (`+Электричество%`, Урон статуса, Фракция, Длительность статуса; `+Магнит%` ничего не даёт).
> * **Меньший врождённый бонус по слабым местам `W` даёт БОЛЬШЕ урона пробоя Магнита**: Поскольку `W` стоит в знаменателе (`2 ÷ (1 + W)` на гуманоидах), оружие с `W = 0` (**весь ближний бой**, **[Нюкор Кува](https://wfsim.app/weapons/Kuva_Nukor)**, **[Ампрекс](https://wfsim.app/weapons/Amprex)**) наносит **ровно в 2× больше** урона пробоя Магнита, чем оружие с `W = 1.0` (**[Ланка](https://wfsim.app/weapons/Lanka)**, **[Рубико Прайм](https://wfsim.app/weapons/Rubico_Prime)**, **[Натарук](https://wfsim.app/weapons/Nataruk)**). Моды на выстрел в голову никогда не меняют `W`.
> * **`+Урон статуса` применяется дважды (`S²`) к DoT пробоя Магнита**: Этап 1 умножается на `S`, а принудительный прок Электричества на Этапе 2 умножается на `S` во второй раз — **`+90%` Урона статуса (`S = 1.9`) усиливает тики DoT пробоя в `3.61×`**.
> * **ПОСЛЕДНЕЕ попадание Электричества (или Газа) задаёт бонус головы `L` для всего пула**: Старые «семена» от выстрелов в голову сохраняются, но один случайный прок в тело сбрасывает второй множитель всего пула до `L = 1.0` и отключает зачёт убийства в голову — тогда как один прок Электричества в голову *после* пробоя Магнита переводит огромный стак пробоя на **`L = 1 + БонусГоловы%`**.
> * **Электричество НЕ обновляет длительность, как Огонь**: Все стаки сливаются в одно число тика, но каждый стак истекает по собственному таймеру 6 с, а ~3-секундное оглушение носителя нельзя обновить, пока оно активно.

## Ключевые формулы

| Механика | Формула / Константа | Область действия и исключения |
| --- | --- | --- |
| **Семя стака Электричества** | `Seed_i = 0.5 × БазаМод × Крит × Часть_i × Фракция × (1 + МодЭлектр) × S` | Фиксируется на каждом проке; 6 тиков за 6 с (`t = 0..5 с`, AoE 3 м) |
| **Тик Электричества / Газа** | `Тик(t) = (∑ Seed_i) × Фракция × L_последн × Защита(t)` | `L_последн` берёт часть тела **самого нового** стака (`1 + БонусГоловы%` против `1.0`) |
| **Магнит до пробоя** | `+100%` (1 стак) + `25%`/доп. стак → **`+325%` на 10 стаках** | Мультипликативно только по Щитам и Сверхзащите (не по Здоровью); блокирует регенерацию |
| **Этап 1 пробоя Магнита** | `Q = МаксПул × 0.5% × N` · `Пакет1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`; гуманоиды `(V=1, A=2)` → итого **`2 ÷ (1 + W)`** |
| **Этап 2 пробоя Магнита** | Принудительный 1 стак Электричества (в тело, ставит `L_последн = 1.0`): `Тик = 0.5 × Пакет1 × S × (1 + МодЭлектр) × F` | **Двойное `S²`** на `+Урон статуса`; игнорирует `+Магнит%` |

---

## 1. Почему Магнит и Электричество работают в одном конвейере

**Электричество** — базовая стихия, а **Магнит** (Холод + Электричество) — комбинированная, однако на уровне движка они жёстко связаны:

1. **Пробой Щитов или Сверхзащиты под Магнитом напрямую создаёт Электричество**: один мгновенный пакет чистого урона Электричеством от пробоя **плюс** один принудительный стак обычного статуса Электричества.
2. **Оба попадают в один и тот же объединённый пул Электричества**: принудительный прок от пробоя использует общий таймер и накопитель пула — и временно сбрасывает якорь части тела `L` всего пула на тело (`1.0`).
3. **Электричество и Газ делят «второй слой попадания в голову»**: это единственные два DoT-статуса, чьи тики приходятся по физической части тела, поэтому понимание правила «последнего стака» для Электричества одновременно объясняет и Газ.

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

## 2. Статус Электричества (Цепь Тесла)

### Базовые свойства и третья модель DoT

DoT-статусы в Warframe используют **три** разные модели движка — Электричество (и Газ) работают по Модели 3:

| Модель движка | Статусы | Отображение тиков | Таймеры длительности |
| --- | --- | --- | --- |
| **1 · Независимая** | Разрез, Токсин | Отдельное число на каждый стак | Независимый таймер 6 с на каждый стак |
| **2 · Объединённая + обновление** | Огонь | 1 общий тик/с | Каждый новый стак **обновляет все старые стаки** |
| **3 · Объединённая, без обновления** | **Электричество, Газ** | 1 общий тик/с | **Независимые таймеры 6 с — старые стаки не обновляются** |

Пять жёстких параметров Электричества:
* **Задержка 0 секунд (мгновенный 1-й тик)**: Тики идут в `t = 0, 1, 2, 3, 4, 5 с` (**6 тиков** за базовые 6 с; даже сильно отрицательная Длительность статуса всё равно наносит тик при `t = 0`).
* **Неограниченное число стаков** с фиксированным радиусом дуги **3 м** вокруг носителя.
* **Необновляемое оглушение ~3 с**: Оглушается только сам носитель (соседи в 3 м получают только урон). Длительность оглушения игнорирует Длительность статуса и **не обновляется, пока действует**.

### Точная формула урона Электричества

```text
Семя стака S(i)    = Мод. База × Крит × ЧастьТела × Фракция × УронСтатуса S
Базовый тик        = 0.5 × (Σ S(i)) × (1 + МодЭлектричества%) × Фракция
Итоговый тик       = Базовый тик × МножительПопадания L × Текущая Броня / Сопротивления / Вирус
```

| Множитель | Значение |
| --- | --- |
| `Мод. База` | Базовый урон × только моды базового урона (без элементальных модов; лучи также умножаются на объединённый мультивыстрел `M` и текущий разгон) |
| `ЧастьТела` | `1.0` тело · `3 × (1 + БонусГоловы%)` по обычной голове (крит в голову удваивает крит. урон: `1 + k × (2×CD - 1)`) |
| `Фракция` | Входит **дважды (`F²`)** — один раз в `S(i)` и ещё раз в общий тик |
| `L` | `1 + БонусГоловы%`, когда пул привязан к голове · `1.0`, когда привязан к телу |

### Второй слой попадания в голову `L` и привязка к последнему стаку

Тики Токсина, Огня, Разреза и Взрыва не бьют по части тела — бонусы выстрела в голову учитываются лишь один раз внутри исходного семени. **Только тики Электричества и Газа попадают в конкретную часть тела**, повторно умножая *весь объединённый пул* на **`L = 1 + БонусГоловы%`** при привязке к голове (мистификаторы **Основной / Вторичный выстрел в голову**, эволюции Инкарнон на выстрел в голову; не учитывает моды точности по слабым местам вроде **Основная точность / Пистолетная точность**).

* **Пример (`+80%` к урону в голову)**: обычный выстрел в голову = `3 × 1.8 = 5.4×`. Токсин/Огонь в голову остаются на **`5.4×`**, тогда как Электричество и Газ достигают `5.4 × 1.8 =` **`9.72×`**.
* **Правило якоря последнего стака**:
  1. **Старые семена не уменьшаются**: более ранние семена от выстрелов и критов в голову сохраняют полный снимок урона.
  2. **Самый последний наложенный стак задаёт `L` и зачёт убийства в голову для всего пула**: 10 проков в голову + 1 прок в тело мгновенно опускают весь пул на `L = 1.0` (без зачёта убийства в голову); 10 проков в тело + 1 прок в голову поднимают все 11 стаков на `L = 1 + БонусГоловы%` (и засчитывают добивание тиком как убийство в голову).
* **Дуги по соседям в 3 м**: Соседи получают полное объединённое семя носителя (включая урон от проков в голову), не получая значок статуса. Получит ли сосед также множитель `L`, зависит от 3D-геометрии от части тела последнего прока носителя до ближайшей части тела соседа (~**5%** в толпе при привязке к голове; **0%** / `L = 1.0` при привязке к телу или дугах от пробоя Магнита на ровной поверхности). Дуги Электричества мгновенно прекращаются со смертью носителя.

#### Пример расчёта: порядок «голова/тело» меняет тик Электричества в 1.8×

**Условия**: базовая форма **[Летум](https://wfsim.app/weapons/Laetum)** (`160` мод. базы, `2.2×` базовый КУ), `+80%` к урону в голову (`P = 5.4`, `L = 1.8`), `+200%` Электричество (`×3`), цель без брони.
Семя за стак (`× 0.5`): тело без крита **`80`** · голова без крита **`432`** · жёлтый крит в голову **`1,900.8`**.

| Последовательность проков | Формула пула | Отображаемый тик | Убийство в голову? |
| --- | --- | :---: | :---: |
| **Голова → Голова → Тело** (не крит) | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **Нет** (последн. = тело) |
| **Тело → Голова → Голова** (не крит) | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **Да** (последн. = голова) |
| **Голова (крит) → Голова → Тело** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **Нет** (крит-семя осталось, `1.8×` потеряно) |
| **Тело → Тело → Голова (крит)** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **Да** (весь пул получил `1.8×`) |

Газ подчиняется точно такой же математике.


---

## 3. Газ против Электричества

Газ (Огонь + Токсин) разделяет с Электричеством **мгновенный 1-й тик при 0 с**, **объединённый тик / независимые таймеры по 6 с**, **якорь последнего стака `L`** и **зачёт убийства оружию**, но имеет 4 ключевых отличия:

| Параметр | Электричество | Газ |
| --- | --- | --- |
| **Масштабирование от модов стихии** | **Да** — `(1 + Электричество%)` | **Нет** — игнорирует моды Огня и Токсина |
| **Лимит стаков и радиус** | **Не ограничен** · фиксированные **3 м** | **10 стаков** · **3 м** + `0.3 м`/стак (макс. **6 м**) |
| **После смерти носителя** | Дуги мгновенно исчезают | **Облако остаётся на месте и дотикивает до конца** |
| **Контроль толпы** | Оглушение носителя ~3 с (не обновляется) | Нет |

---

## 4. Статус Магнита и двухэтапный пробой

Магнит работает в две отдельные фазы: **усиление урона до пробоя** и **двухэтапный взрыв при пробое**.


### Фаза 1: до пробоя (стаки сбоя Магнита)
* **Длительность и лимит**: **6 с** на стак, предел **10 стаков** (замена по принципу FIFO между всеми источниками).
* **Множитель по Щитам и Сверхзащите**: **+100%** (`2.00×`) на 1 стаке, **+25%** за каждый дополнительный стак, до **+325% (`4.25×`) на 10 стаках**; также останавливает естественное восстановление щитов. Действует строго по Щитам и Сверхзащите — никогда по Здоровью.

### Фаза 2: момент пробоя (формула из 4 шагов)

В момент, когда Щиты или Сверхзащита пробиваются при наличии `N` стаков Магнита (`1 ≤ N ≤ 10`), движок **фиксирует `N`** и приписывает **все модификаторы (`W`, `+Электричество%`, Урон статуса, Длительность статуса, Фракция) оружию, совершившему пробой** — даже если все 10 стаков Магнита наложил другой праймер:

```text
Шаг 1 · Исходник:          Q = Макс. Щиты или Сверхзащита × 0.5% × N
Шаг 2 · Нормализация W:    Norm = Q ÷ (1 + max(W, 0) × V)
                           Базовое семя пробоя = Norm × S (1-й раз) × Фактор цели A × Финальный бафф
Шаг 3 · Пакет Этапа 1:     Пакет1 = Базовое семя пробоя × Фракция × Броня / Сопротивления
Шаг 4 · Электричество Эт.2: Принуд. семя = Базовое семя пробоя × S (2-й раз → S²) × Фракция
```

* **Этап 1 (разовый пакет пробоя)**: Фиксированное попадание в тело, не критует, игнорирует бонусы выстрела в голову и `+Магнит%`, наносит урон даже целям с иммунитетом к *прокам* Электричества и **каскадно запускает** второй пробой Магнита, если пакет пробоя Сверхзащиты разбивает находящиеся под ней Щиты.
* **Этап 2 (принудительный прок Электричества — двойное `S²`)**: Добавляет 1 обычный стак Электричества в общий пул (1-й тик при `0 с`, длительность `6 с`, дуга `3 м`). Поскольку `S` применяется на Шаге 2 и ещё раз на Шаге 4, **Урон статуса масштабирует DoT квадратично (`S²`)** — `+90%` Урона статуса (`S = 1.9`) умножают тики DoT пробоя в **`3.61×`**. Использует **`+Электричество%`**, Длительность статуса и Фракцию (`F²`) пробивающего оружия, игнорируя `+Магнит%`.

### Все 5 тиров врождённого бонуса по слабым местам (`W`)

**`W`** — скрытое врождённое свойство базового профиля каждого оружия (наследуется формами Инкарнон и альт-огнём; **полностью не зависит от модов на выстрел в голову, мистификаторов или эволюций**). Так как `W` находится в знаменателе `1 + max(W, 0) × V`, **меньший `W` даёт больший урон пробоя Магнита**:

```text
Magnetic Break Humanoid Multiplier  2 / (1 + W)   (lower W = higher break damage)
  W = 0.0  [####################]  2.00x Q  (10.0% pool @ 10 stacks) — All Melee, Kuva Nukor, Amprex
  W = 0.2  [################    ]  1.67x Q  ( 8.3% pool @ 10 stacks) — Torid, Phantasma, Tenet Cycron
  W = 0.4  [##############      ]  1.43x Q  ( 7.1% pool @ 10 stacks) — Vectis / Vulkar / Snipetron
  W = 0.5  [#############       ]  1.33x Q  ( 6.7% pool @ 10 stacks) — Laetum, Burston, Phenmor
  W = 1.0  [##########          ]  1.00x Q  ( 5.0% pool @ 10 stacks) — Lanka, Rubico, Nataruk, Akarius
```

| Врожд. `W` | Множ. гуманоида `2÷(1+W)` | % пула на 10 ст. | Типичные классы и представители оружия |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **Весь ближний бой** (**[Глефа Прайм](https://wfsim.app/weapons/Glaive_Prime)**, **[Зорис](https://wfsim.app/weapons/Xoris)**, **[Гармония](https://wfsim.app/weapons/Harmony)**, **[Ненависть](https://wfsim.app/weapons/Hate)**, **[Окина Прайм](https://wfsim.app/weapons/Okina_Prime)**), большинство Арч-пушек (**[Грэттлер](https://wfsim.app/weapons/Grattler)**, **[Император Вандал](https://wfsim.app/weapons/Imperator_Vandal)**, **[Аянга Кува](https://wfsim.app/weapons/Kuva_Ayanga)**, **[Корвас Прайм](https://wfsim.app/weapons/Corvas_Prime)**), лучи/гранатомёты без бонуса слабых мест (**[Ампрекс](https://wfsim.app/weapons/Amprex)**, **[Игнис Призрак](https://wfsim.app/weapons/Ignis_Wraith)**, **[Арка Плазмор Догмат](https://wfsim.app/weapons/Tenet_Arca_Plasmor)**, **[Огрис Кува](https://wfsim.app/weapons/Kuva_Ogris)**, **[Тонкор Кува](https://wfsim.app/weapons/Kuva_Tonkor)**, **[Посланник Догмат](https://wfsim.app/weapons/Tenet_Envoy)**, **[Стальта](https://wfsim.app/weapons/Stahlta)**, **[Кара Прайм](https://wfsim.app/weapons/Scourge_Prime)**, **[Нюкор Кува](https://wfsim.app/weapons/Kuva_Nukor)**, **[Атомос](https://wfsim.app/weapons/Atomos)**, **[Гаммакор](https://wfsim.app/weapons/Gammacor)**, **[Компресса Прайм](https://wfsim.app/weapons/Kompressa_Prime)**, **[Спектра Вандал](https://wfsim.app/weapons/Spectra_Vandal)**, **[Покс Кода](https://wfsim.app/weapons/Coda_Pox)**, **[Ангстрем Призма](https://wfsim.app/weapons/Prisma_Angstrum)**) |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | Автоматические винтовки, дробовики, автопистолеты, оружие Стражей (**[Торид](https://wfsim.app/weapons/Torid)**, **[Глаксион Догмат](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Фантазма Прайм](https://wfsim.app/weapons/Phantasma_Prime)**, **[Вепрь Прайм](https://wfsim.app/weapons/Boar_Prime)**, **[Стран Прайм](https://wfsim.app/weapons/Strun_Prime)**, **[Феларкс](https://wfsim.app/weapons/Felarx)**, **[Седо Прайм](https://wfsim.app/weapons/Cedo_Prime)**, **[Собек Кува](https://wfsim.app/weapons/Kuva_Sobek)**, **[Брамма Кува](https://wfsim.app/weapons/Kuva_Bramma)**, **[Зарр Кува](https://wfsim.app/weapons/Kuva_Zarr)**, **[Чаккхарр Кува](https://wfsim.app/weapons/Kuva_Chakkhurr)**, **[Брэйтон Прайм](https://wfsim.app/weapons/Braton_Prime)**, **[Болтор Прайм](https://wfsim.app/weapons/Boltor_Prime)**, **[Сома Прайм](https://wfsim.app/weapons/Soma_Prime)**, **[Сикрон Догмат](https://wfsim.app/weapons/Tenet_Cycron)**, **[Окукор](https://wfsim.app/weapons/Ocucor)**, **[Фурис](https://wfsim.app/weapons/Furis)**, **[Парные Токсоцисты](https://wfsim.app/weapons/Dual_Toxocyst)**, **[Эпитаф Прайм](https://wfsim.app/weapons/Epitaph_Prime)**, **[Верглас Прайм](https://wfsim.app/weapons/Verglas_Prime)**, **[Хэлструм](https://wfsim.app/weapons/Helstrum)**) |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **Ровно 6 классических снайперских винтовок**: **[Вектис](https://wfsim.app/weapons/Vectis) / [Вектис Прайм](https://wfsim.app/weapons/Vectis_Prime)**, **[Вулкар](https://wfsim.app/weapons/Vulkar) / [Вулкар Призрак](https://wfsim.app/weapons/Vulkar_Wraith)**, **[Снайптрон](https://wfsim.app/weapons/Snipetron) / [Снайптрон Вандал](https://wfsim.app/weapons/Snipetron_Vandal)** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | Полуавтоматические и отсечные винтовки, точные пистолеты, метательные ножи (**[Фенмор](https://wfsim.app/weapons/Phenmor)**, **[Бёрстон Прайм](https://wfsim.app/weapons/Burston_Prime)**, **[Латрон Прайм](https://wfsim.app/weapons/Latron_Prime)**, **[Сибарис Прайм](https://wfsim.app/weapons/Sybaris_Prime)**, **[Тайберон Прайм](https://wfsim.app/weapons/Tiberon_Prime)**, **[Ленц](https://wfsim.app/weapons/Lenz)**, **[Феррокс](https://wfsim.app/weapons/Ferrox)**, **[Летум](https://wfsim.app/weapons/Laetum)**, **[Лекс Прайм](https://wfsim.app/weapons/Lex_Prime)**, **[Сикарус Прайм](https://wfsim.app/weapons/Sicarus_Prime)**, **[Предвестник Прайм](https://wfsim.app/weapons/Knell_Prime)**, **[Плинкс Догмат](https://wfsim.app/weapons/Tenet_Plinx)**, **[Катаболист Кода](https://wfsim.app/weapons/Coda_Catabolyst)**, **[Атодай Прайм](https://wfsim.app/weapons/Athodai_Prime)**, **[Гримуар](https://wfsim.app/weapons/Grimoire)**, **[Мэрлок](https://wfsim.app/weapons/Marelok)**, **[Мосолон](https://wfsim.app/weapons/Mausolon)**, **[Цингас](https://wfsim.app/weapons/Cyngas)**) |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | Луки, старшие снайперские винтовки / рельсотроны и отдельные взрывные исключения (**[Ланка](https://wfsim.app/weapons/Lanka)**, **[Рубико](https://wfsim.app/weapons/Rubico) / [Рубико Прайм](https://wfsim.app/weapons/Rubico_Prime)**, **[Перигаль Прайм](https://wfsim.app/weapons/Perigale_Prime)**, **[Оптикор Вандал](https://wfsim.app/weapons/Opticor_Vandal)**, **[Натарук](https://wfsim.app/weapons/Nataruk)**, **[Страх](https://wfsim.app/weapons/Dread)**, **[Парис Прайм](https://wfsim.app/weapons/Paris_Prime)**, **[Кернунн Прайм](https://wfsim.app/weapons/Cernos_Prime)**, **[Дайкю Прайм](https://wfsim.app/weapons/Daikyu_Prime)**, **[Синта](https://wfsim.app/weapons/Cinta)**, **[Митра](https://wfsim.app/weapons/Miter)**, **[Акцельтра Прайм](https://wfsim.app/weapons/Acceltra_Prime)**, **[Акариус Прайм](https://wfsim.app/weapons/Akarius_Prime)**) |

**Коэффициенты слабых мест цели `(V, A)`**:
* **Стандартные гуманоиды** (Тяжёлый пулемётчик, Член экипажа, Тракс, Легацит): `V = 1.0, A = 2.0` → полный двукратный разброс от `W = 0.0` до `W = 1.0`.
* **Разрушитель-Пожиратель**: `V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)` (все 5 тиров укладываются в 5% от `2.00 × Q`).
* **Техрот Бабау и Послушники**: пропускают нормализацию → плоские **`1.00 × Q`** независимо от `W`.

### Взаимодействие с пулом Электричества от выстрелов в голову

Поскольку принудительный прок Электричества Этапа 2 входит в общий пул как **попадание в тело**:
1. Пробой временно опускает уже существующий привязанный к голове пул Электричества до `L = 1.0` (ранее созданные семена от выстрелов в голову не страдают).
2. Наложение **1 обычного прока Электричества в голову после пробоя** возвращает весь пул на `L = 1 + БонусГоловы%` — **умножая на ваш бонус выстрела в голову даже гигантское семя от пробоя Щитов/Сверхзащиты**.

---

## 5. Примеры расчётов

#### Пошаговый пробой Сверхзащиты: Летум (W=0.5) от голого до S² + Фракция + перевод в голову

**Цель**: Порабощённый тяжёлый пулемётчик Эксимус 50-го ур. Стального Пути (броня снята, макс. Сверхзащита **`103,623`**, `V=1, A=2`) с **10 стаками Магнита**.
**Пробивающее оружие**: **[Летум](https://wfsim.app/weapons/Laetum)** (`W = 0.5`, `+80%` урон в голову, `+200%` Магнит).

1. **Исходник**: `Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **Нормализация слабых мест**: `5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **Пошаговый рост урона**:
   * **Без модов** (нет Электр., нет S, нет Фракции): Этап 1 **`6,908`** · Тик Этапа 2 **`3,454`** (6 тиков = `20,724`; `+200%` Магнита и `+80%` в голову здесь дают 0 эффекта).
   * **`+165%` Электричество**: Этап 1 по-прежнему **`6,908`** · Тик Этапа 2 `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**.
   * **Добавляем `+90%` Урона статуса (`S = 1.9`)**: Этап 1 **`13,126`** (`1× S`) · Тик Этапа 2 **`33,044`** (`1.9² = 3.61×` от `9,153`).
   * **Добавляем `+55%` Фракции (`F = 1.55`)**: Этап 1 **`20,345`** · Тик Этапа 2 **`79,387`** (`F²`).
   * **При `900` Брони** (`51.96%` снижения, `× 0.4804`): Этап 1 **`9,774`** · Тик Этапа 2 **`38,138`**.
   * **Снятая броня + 1 прок Электричества в голову после пробоя (`L = 1.8`)**: Одно только семя пробоя подскакивает до **`142,897`/тик**.


#### Все 5 тиров W на пробое щита Члена экипажа 100-го ур. СП (Макс. Щит 19,157 · 10 стаков · Q = 957.85)

| Тир пробивающего оружия | Норм. `Q÷(1+W)` | Этап 1 (без модов) | Тик Электр. (без модов) | `+165% Электр. +90% S`: Этап 1 | `+165% Электр. +90% S`: Тик (`S²`) | К `W=1.0` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**: **[Нюкор Кува](https://wfsim.app/weapons/Kuva_Nukor)** / **[Глефа Прайм](https://wfsim.app/weapons/Glaive_Prime)** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**: **[Торид](https://wfsim.app/weapons/Torid)** / **[Сикрон Догмат](https://wfsim.app/weapons/Tenet_Cycron)** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**: **[Вектис Прайм](https://wfsim.app/weapons/Vectis_Prime)** / **[Вулкар Призрак](https://wfsim.app/weapons/Vulkar_Wraith)** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**: **[Летум](https://wfsim.app/weapons/Laetum)** / **[Бёрстон Прайм](https://wfsim.app/weapons/Burston_Prime)** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**: **[Ланка](https://wfsim.app/weapons/Lanka)** / **[Рубико Прайм](https://wfsim.app/weapons/Rubico_Prime)** / **[Натарук](https://wfsim.app/weapons/Nataruk)** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

Контрольные точки по уровням и 1 стаку: **[Нюкор Кува](https://wfsim.app/weapons/Kuva_Nukor)** (`W = 0`, 10 стаков) тикает на `806` на 80-м ур. (`16,128` щита), `661` с `-18%` **Разрушение щита** (`13,225`), `958` на 100-м ур. (`19,157`) и `1,097` на 120-м ур. (`21,948`). На 1 стаке по Члену экипажа с `14,789` щита (`Q = 73.95`) **[Гаммакор](https://wfsim.app/weapons/Gammacor)** (`W = 0`) тикает **`74`** против **`37`** у **[Ланка](https://wfsim.app/weapons/Lanka)** (`W = 1.0`) (и `92` против `46` по Элитному члену экипажа с `18,486` щита).


#### Сравнение классов целей (Гуманоид против Разрушителя-Пожирателя против Бабау/Послушника · Пул 100k · 900 Брони)

**Условия**: `100,000` Щитов/Сверхзащиты, 10 стаков Магнита (`Q = 5,000`), `+165%` Электричество, `+90%` Урон статуса (`S = 1.9`), `+55%` Фракция (`1.55`), `+80%` Голова (`L = 1.8`), `900` Брони (`× 0.4804`).

| Класс цели `(V, A)` | `W` оружия | Норм. | Этап 1 (после брони) | Тик Этапа 2 в тело | Перевод в голову (`L=1.8`) |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Стандартный гуманоид** (`V=1.0, A=2.0`) | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| То же | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| То же | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **Разрушитель-Пожиратель** (`V=0.05, A=2.0`) | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **Техрот Бабау / Послушники** (`1.0 × Q`) | Любое `W` | 5,000 *(×1)* | **7,074** | **27,603** | **49,686** |


---

## 6. Сравнительная таблица

| Параметр | Магнит (Сбой + Пробой) | Электричество (Цепь Тесла) | Газ (Газовое облако) |
| --- | --- | --- | --- |
| **Стихии** | Холод + Электричество | Базовая (Электричество) | Огонь + Токсин |
| **1-й тик и длительность** | Мгновенный пакет + `0 с` принуд. Электр. (`6 с`) | **`0 с`** (`0..5 с`, 6 тиков) | **`0 с`** (`0..5 с`, 6 тиков) |
| **Лимит стаков** | `10` стаков (FIFO) | **Не ограничен** | **`10` стаков** |
| **Модель таймеров** | Фиксирует `N` при пробое; входит в пул Электр. | Объединённый тик, независимые таймеры (без обновления) | Объединённый тик, независимые таймеры (без обновления) |
| **Моды стихии** | Игнорирует Магнит%; **берёт Электричество% пробивающего** | **Да** `(1 + Электричество%)` | **Нет** (игнорирует Огонь и Токсин) |
| **Урон статуса** | Пакет `1×`, принуд. Электр. **двойное `S²`** | `1×` (`S`) | `1×` (`S`) |
| **Врождённое `W`** | **Обратное**: `2÷(1+W)` на гуманоидах | Нет | Нет |
| **2-й слой головы `L`** | Входит в тело; привязан к последнему стаку Электр. | **Да** (последний стак задаёт весь пул) | **Да** (последний стак задаёт весь пул) |
| **Площадь и смерть** | Наследует дугу 3 м; исчезает со смертью | Фикс. **3 м**; исчезает со смертью носителя | **3 м → 6 м**; **остаётся после смерти носителя** |
| **Контроль / польза** | `+100%–+325%` по Щитам/Сверхзащите, стоп регена | Оглушение носителя ~3 с (**без обновления**) | Нет |

---

## 7. Мифы и реальность

> [!MYTH]
> **Myth**: Пробой Магнита всегда наносит 3% за стак от максимальных Щитов/Сверхзащиты, одинаково для любого оружия.
> **Reality**: Базовый коэффициент — **0.5% за стак**, делённый на `1 + max(W, 0) × V` и умноженный на фактор цели `A`. По гуманоидам (`2 ÷ (1 + W)`) **оружие с `W = 0` (весь ближний бой, [Нюкор Кува](https://wfsim.app/weapons/Kuva_Nukor)) наносит в 2× больше** урона пробоя, чем **оружие с `W = 1.0` ([Ланка](https://wfsim.app/weapons/Lanka), [Рубико Прайм](https://wfsim.app/weapons/Rubico_Prime))**.

> [!MYTH]
> **Myth**: Установка мистификаторов на выстрел в голову или модов на урон в голову повышает `W` и снижает урон пробоя Магнита.
> **Reality**: `W` — фиксированная врождённая характеристика оружия, на которую не влияет ни один мод, мистификатор или эволюция. Бонус выстрела в голову никогда не режет пробой Магнита — и даже усиливает его, как только прок Электричества в голову после пробоя переведёт пул на `L`.

> [!MYTH]
> **Myth**: Пробой Магнита использует моды праймера, наложившего Магнит, и масштабируется от `+Магнит%`.
> **Reality**: Все характеристики берутся с **оружия, которое пробило Щиты или Сверхзащиту**. Этап 2 игнорирует `+Магнит%` и масштабируется от **`+Электричество%`**, Длительности статуса, Фракции и Урона статуса пробивающего оружия.

> [!MYTH]
> **Myth**: Урон статуса применяется к Электричеству от пробоя Магнита только один раз.
> **Reality**: Этап 1 умножается на `S`, а принудительный прок Электричества Этапа 2 умножается на `S` второй раз — давая **квадратичное масштабирование `S²`** (`+90%` Урона статуса = `3.61×` урона тика).

> [!MYTH]
> **Myth**: Электричество бесконечно обновляет длительность и оглушение, как Огонь.
> **Reality**: Электричество объединяется в одно отображаемое число, но **каждый стак истекает по собственному таймеру 6 с**, а его ~3-секундное оглушение **нельзя обновить, пока оно активно**.

> [!MYTH]
> **Myth**: Попадание в тело после выстрелов в голову не влияет на ранее наложенные в голову стаки Электричества или Газа.
> **Reality**: Прежние семена от выстрелов в голову остаются прежними, но **часть тела последнего прока мгновенно задаёт множитель попадания `L` и зачёт убийства в голову для всего пула** (`Голова → Голова → Тело` против `Тело → Голова → Голова` отличается в `1 + БонусГоловы%`).

## Appendix: Complete Weapon Native Weakpoint (W) Index

### W = 0.0 (Humanoid net 2.00× · 87 non-melee + all 229 melee)

[Adarza Claws](https://wfsim.app/weapons/Adarza_Claws), [Chesa Claws](https://wfsim.app/weapons/Chesa_Claws), [Crescent Claws](https://wfsim.app/weapons/Crescent_Claws), [Helminth Claws](https://wfsim.app/weapons/Helminth_Claws), [Huras Claws](https://wfsim.app/weapons/Huras_Claws), [Lizzie](https://wfsim.app/weapons/Lizzie), [Medjay Claws](https://wfsim.app/weapons/Medjay_Claws), [Panzer Claws](https://wfsim.app/weapons/Panzer_Claws), [Pharaoh Claws](https://wfsim.app/weapons/Pharaoh_Claws), [Raksa Claws](https://wfsim.app/weapons/Raksa_Claws), [Sahasa Claws](https://wfsim.app/weapons/Sahasa_Claws), [Sly Claws](https://wfsim.app/weapons/Sly_Claws), [Smeeta Claws](https://wfsim.app/weapons/Smeeta_Claws), [Sunika Claws](https://wfsim.app/weapons/Sunika_Claws), [Vasca Claws](https://wfsim.app/weapons/Vasca_Claws), [Venari Claws](https://wfsim.app/weapons/Venari_Claws), [Venari Prime Claws](https://wfsim.app/weapons/Venari_Prime_Claws), [Vizier Claws](https://wfsim.app/weapons/Vizier_Claws), [Ампрекс](https://wfsim.app/weapons/Amprex), [Ангстрем](https://wfsim.app/weapons/Angstrum), [Ангстрем Призма](https://wfsim.app/weapons/Prisma_Angstrum), [Арка Плазмор](https://wfsim.app/weapons/Arca_Plasmor), [Арка Плазмор Догмат](https://wfsim.app/weapons/Tenet_Arca_Plasmor), [Атомос](https://wfsim.app/weapons/Atomos), [Афентис](https://wfsim.app/weapons/Afentis), [Афентис Прайм](https://wfsim.app/weapons/Afentis_Prime), [Величественный Клинок](https://wfsim.app/weapons/Exalted_Blade), [Гаммакор](https://wfsim.app/weapons/Gammacor), [Деконструктор](https://wfsim.app/weapons/Deconstructor), [Деконструктор Прайм](https://wfsim.app/weapons/Deconstructor_Prime), [Декс Пиксия](https://wfsim.app/weapons/Dex_Pixia), [Джавлок](https://wfsim.app/weapons/Javlok), [Дивата](https://wfsim.app/weapons/Diwata), [Дробленая Плеть](https://wfsim.app/weapons/Shattered_Lash), [Железный посох](https://wfsim.app/weapons/Iron_Staff), [Зарядник Погребального Огня](https://wfsim.app/weapons/Balefire_Charger), [Игнис](https://wfsim.app/weapons/Ignis), [Игнис Призрак](https://wfsim.app/weapons/Ignis_Wraith), [Кантаре](https://wfsim.app/weapons/Cantare), [Кара](https://wfsim.app/weapons/Scourge), [Кара Прайм](https://wfsim.app/weapons/Scourge_Prime), [Кастанас](https://wfsim.app/weapons/Castanas), [Когтехлыст](https://wfsim.app/weapons/Whipclaw), [Когти Валькирии](https://wfsim.app/weapons/Valkyr_Talons), [Когти Гаруды](https://wfsim.app/weapons/Garuda_Talons), [Когти Гаруды Прайм](https://wfsim.app/weapons/Garuda_Prime_Talons), [Когти Тени](https://wfsim.app/weapons/Shadow_Claws), [Компресса](https://wfsim.app/weapons/Kompressa), [Компресса Прайм](https://wfsim.app/weapons/Kompressa_Prime), [Кулаки Оползень](https://wfsim.app/weapons/Landslide_Fists), [Кулстар](https://wfsim.app/weapons/Kulstar), [Лук Артемиды](https://wfsim.app/weapons/Artemis_Bow), [Ноктуа](https://wfsim.app/weapons/Noctua), [Нюкор](https://wfsim.app/weapons/Nukor), [Нюкор Кува](https://wfsim.app/weapons/Kuva_Nukor), [Огрис](https://wfsim.app/weapons/Ogris), [Огрис Кува](https://wfsim.app/weapons/Kuva_Ogris), [Пента](https://wfsim.app/weapons/Penta), [Пента Кармин](https://wfsim.app/weapons/Carmine_Penta), [Покс](https://wfsim.app/weapons/Pox), [Покс Кода](https://wfsim.app/weapons/Coda_Pox), [Посланник Догмат](https://wfsim.app/weapons/Tenet_Envoy), [Пророк](https://wfsim.app/weapons/Seer), [Пророк Кува](https://wfsim.app/weapons/Kuva_Seer), [Пустынный Ветер](https://wfsim.app/weapons/Desert_Wind), [Регуляторы](https://wfsim.app/weapons/Regulators), [Сайотид](https://wfsim.app/weapons/Scyotid), [Санкти Кастанас](https://wfsim.app/weapons/Sancti_Castanas), [Секура Пента](https://wfsim.app/weapons/Secura_Penta), [Симулор](https://wfsim.app/weapons/Simulor), [Синоидальный гаммакор](https://wfsim.app/weapons/Synoid_Gammacor), [Синоидальный Симулор](https://wfsim.app/weapons/Synoid_Simulor), [Слава](https://wfsim.app/weapons/Glory), [Спектра](https://wfsim.app/weapons/Spectra), [Спектра Вандал](https://wfsim.app/weapons/Spectra_Vandal), [Стаг](https://wfsim.app/weapons/Stug), [Стальта](https://wfsim.app/weapons/Stahlta), [Статикор](https://wfsim.app/weapons/Staticor), [Талоны](https://wfsim.app/weapons/Talons), [Теневые Клоны](https://wfsim.app/weapons/Shadow_Clones), [Тонкор](https://wfsim.app/weapons/Tonkor), [Тонкор Кува](https://wfsim.app/weapons/Kuva_Tonkor), [Чистильщик-1](https://wfsim.app/weapons/Purgator_1), [Эгрит](https://wfsim.app/weapons/Aegrit), [Эксергис](https://wfsim.app/weapons/Exergis), [Эмболист](https://wfsim.app/weapons/Embolist), [Ядрокол](https://wfsim.app/weapons/Corecracker)

### W = 0.2 (Humanoid net 1.67× · 214 non-melee)

[AX-52](https://wfsim.app/weapons/AX-52), [MK1-Брэйтон](https://wfsim.app/weapons/MK1-Braton), [MK1-Стран](https://wfsim.app/weapons/MK1-Strun), [MK1-Фурис](https://wfsim.app/weapons/MK1-Furis), [Азима](https://wfsim.app/weapons/Azima), [Акбронко](https://wfsim.app/weapons/Akbronco), [Акбронко Прайм](https://wfsim.app/weapons/Akbronco_Prime), [Акджагара](https://wfsim.app/weapons/Akjagara), [Акджагара Прайм](https://wfsim.app/weapons/Akjagara_Prime), [Акзани](https://wfsim.app/weapons/Akzani), [Аксомати](https://wfsim.app/weapons/Aksomati), [Аксомати Прайм](https://wfsim.app/weapons/Aksomati_Prime), [Акстилетто](https://wfsim.app/weapons/Akstiletto), [Акстилетто Прайм](https://wfsim.app/weapons/Akstiletto_Prime), [Альтернокс](https://wfsim.app/weapons/Alternox), [Альтернокс Прайм](https://wfsim.app/weapons/Alternox_Prime), [Арбуцеп](https://wfsim.app/weapons/Arbucep), [Аргонак](https://wfsim.app/weapons/Argonak), [Артакс](https://wfsim.app/weapons/Artax), [Астилла](https://wfsim.app/weapons/Astilla), [Астилла Прайм](https://wfsim.app/weapons/Astilla_Prime), [Афурис](https://wfsim.app/weapons/Afuris), [Афурис Прайм](https://wfsim.app/weapons/Afuris_Prime), [Аянга Кува](https://wfsim.app/weapons/Kuva_Ayanga), [База](https://wfsim.app/weapons/Baza), [База Прайм](https://wfsim.app/weapons/Baza_Prime), [Басму](https://wfsim.app/weapons/Basmu), [Бассоцист Кода](https://wfsim.app/weapons/Coda_Bassocyst), [Баттакор](https://wfsim.app/weapons/Battacor), [Болтор](https://wfsim.app/weapons/Boltor), [Болтор Прайм](https://wfsim.app/weapons/Boltor_Prime), [Бракк](https://wfsim.app/weapons/Brakk), [Бракк Кува](https://wfsim.app/weapons/Kuva_Brakk), [Брамма Кува](https://wfsim.app/weapons/Kuva_Bramma), [Бронко](https://wfsim.app/weapons/Bronco), [Бронко Прайм](https://wfsim.app/weapons/Bronco_Prime), [Брэйтон](https://wfsim.app/weapons/Braton), [Брэйтон Вандал](https://wfsim.app/weapons/Braton_Vandal), [Брэйтон Прайм](https://wfsim.app/weapons/Braton_Prime), [Бубонико](https://wfsim.app/weapons/Bubonico), [Бубонико Кода](https://wfsim.app/weapons/Coda_Bubonico), [Бузлок](https://wfsim.app/weapons/Buzlok), [Вадария Прайм](https://wfsim.app/weapons/Vadarya_Prime), [Велокс](https://wfsim.app/weapons/Velox), [Велокс Прайм](https://wfsim.app/weapons/Velox_Prime), [Велоцитус](https://wfsim.app/weapons/Velocitus), [Вепрь](https://wfsim.app/weapons/Boar), [Вепрь Прайм](https://wfsim.app/weapons/Boar_Prime), [Верглас](https://wfsim.app/weapons/Verglas), [Верглас Прайм](https://wfsim.app/weapons/Verglas_Prime), [Веспер 77](https://wfsim.app/weapons/Vesper_77), [Винквибус](https://wfsim.app/weapons/vinquibus), [Вондар](https://wfsim.app/weapons/Vondar), [Вулклок](https://wfsim.app/weapons/Vulklok), [Вэйкор Хек](https://wfsim.app/weapons/Vaykor_Hek), [Гадюка](https://wfsim.app/weapons/Viper), [Гадюка Призрак](https://wfsim.app/weapons/Viper_Wraith), [Гема](https://wfsim.app/weapons/Hema), [Гема Кода](https://wfsim.app/weapons/Coda_Hema), [Глаксион](https://wfsim.app/weapons/Glaxion), [Глаксион Вандал](https://wfsim.app/weapons/Glaxion_Vandal), [Глаксион Догмат](https://wfsim.app/weapons/Tenet_Glaxion), [Горгона](https://wfsim.app/weapons/Gorgon), [Горгона Призма](https://wfsim.app/weapons/Prisma_Gorgon), [Горгона Призрак](https://wfsim.app/weapons/Gorgon_Wraith), [Готва Прайм](https://wfsim.app/weapons/Gotva_Prime), [Граката](https://wfsim.app/weapons/Grakata), [Граката Призма](https://wfsim.app/weapons/Prisma_Grakata), [Грэттлер](https://wfsim.app/weapons/Grattler), [Грэттлер Кува](https://wfsim.app/weapons/Kuva_Grattler), [Декс Фурис](https://wfsim.app/weapons/Dex_Furis), [Дера](https://wfsim.app/weapons/Dera), [Дера Вандал](https://wfsim.app/weapons/Dera_Vandal), [Детрон](https://wfsim.app/weapons/Detron), [Детрон Догмат](https://wfsim.app/weapons/Tenet_Detron), [Диплос Догмат](https://wfsim.app/weapons/Tenet_Diplos), [Дракгун](https://wfsim.app/weapons/Drakgoon), [Дракгун Кува](https://wfsim.app/weapons/Kuva_Drakgoon), [ЕФВ-5 Юпитер](https://wfsim.app/weapons/EFV-5_Jupiter), [Жало](https://wfsim.app/weapons/Stinger), [Зарр](https://wfsim.app/weapons/Zarr), [Зарр Кува](https://wfsim.app/weapons/Kuva_Zarr), [Зенит](https://wfsim.app/weapons/Zenith), [Зимос](https://wfsim.app/weapons/Zymos), [Император](https://wfsim.app/weapons/Imperator), [Император Вандал](https://wfsim.app/weapons/Imperator_Vandal), [Карак](https://wfsim.app/weapons/Karak), [Карак Кува](https://wfsim.app/weapons/Kuva_Karak), [Карак Призрак](https://wfsim.app/weapons/Karak_Wraith), [Кванта](https://wfsim.app/weapons/Quanta), [Кванта Вандал](https://wfsim.app/weapons/Quanta_Vandal), [Кванта Догмат](https://wfsim.app/weapons/Tenet_Quanta), [Кватц](https://wfsim.app/weapons/Quatz), [Комм](https://wfsim.app/weapons/Kohm), [Комм Кува](https://wfsim.app/weapons/Kuva_Kohm), [Коммак](https://wfsim.app/weapons/Kohmak), [Коморекс](https://wfsim.app/weapons/Komorex), [Конвектрикс](https://wfsim.app/weapons/Convectrix), [Корвас](https://wfsim.app/weapons/Corvas), [Корвас Прайм](https://wfsim.app/weapons/Corvas_Prime), [Коринф](https://wfsim.app/weapons/Corinth), [Коринф Прайм](https://wfsim.app/weapons/Corinth_Prime), [Кортеж](https://wfsim.app/weapons/Cortege), [Криотра](https://wfsim.app/weapons/Cryotra), [Куартакк](https://wfsim.app/weapons/Quartakk), [Куартакк Кува](https://wfsim.app/weapons/Kuva_Quartakk), [Лазерная винтовка](https://wfsim.app/weapons/Laser_Rifle), [Лазерная винтовка Прайм](https://wfsim.app/weapons/Prime_Laser_Rifle), [Лазерный пистолет](https://wfsim.app/weapons/Burst_Laser), [Лазерный Пистолет Прайм](https://wfsim.app/weapons/Burst_Laser_Prime), [Лазерный пистолет Призма](https://wfsim.app/weapons/Prisma_Burst_Laser), [Лань](https://wfsim.app/weapons/Hind), [Лань Кува](https://wfsim.app/weapons/Kuva_Hind), [Ларкспур](https://wfsim.app/weapons/Larkspur), [Ларкспур Прайм](https://wfsim.app/weapons/Larkspur_Prime), [Мандонель](https://wfsim.app/weapons/Mandonel), [Мара Детрон](https://wfsim.app/weapons/Mara_Detron), [Морга](https://wfsim.app/weapons/Morgha), [Мультрон](https://wfsim.app/weapons/Multron), [Муталист Кванта](https://wfsim.app/weapons/Mutalist_Quanta), [Нагантака](https://wfsim.app/weapons/Nagantaka), [Нагантака Прайм](https://wfsim.app/weapons/Nagantaka_Prime), [Окукор](https://wfsim.app/weapons/Ocucor), [Пантера](https://wfsim.app/weapons/Panthera), [Пантера Прайм](https://wfsim.app/weapons/Panthera_Prime), [Парацист](https://wfsim.app/weapons/Paracyst), [Парная Рогга](https://wfsim.app/weapons/Twin_Rogga), [Парные гадюки](https://wfsim.app/weapons/Twin_Vipers), [Парные Гадюки Призрак](https://wfsim.app/weapons/Twin_Vipers_Wraith), [Парные Гракаты](https://wfsim.app/weapons/Twin_Grakatas), [Парные гремлины](https://wfsim.app/weapons/Twin_Gremlins), [Парные Гремлины Призма](https://wfsim.app/weapons/Prisma_Twin_Gremlins), [Парные Декурионы](https://wfsim.app/weapons/Dual_Decurion), [Парные Декурионы Призма](https://wfsim.app/weapons/Prisma_Dual_Decurions), [Парные Стаббы Кува](https://wfsim.app/weapons/Kuva_Twin_Stubbas), [Парные Токсоцисты](https://wfsim.app/weapons/Dual_Toxocyst), [Парные Торксики Кода](https://wfsim.app/weapons/Dual_Coda_Torxica), [Парные цестры](https://wfsim.app/weapons/Dual_Cestra), [Парные Цестры Секура](https://wfsim.app/weapons/Secura_Dual_Cestra), [Парный Коммак](https://wfsim.app/weapons/Twin_Kohmak), [Пирана](https://wfsim.app/weapons/Pyrana), [Пирана Прайм](https://wfsim.app/weapons/Pyrana_Prime), [Потоковая Винтовка](https://wfsim.app/weapons/Flux_Rifle), [Потоковая Винтовка Догмат](https://wfsim.app/weapons/Tenet_Flux_Rifle), [Пулемёт смерти](https://wfsim.app/weapons/Deth_Machine_Rifle), [Пулемёт Смерти Прайм](https://wfsim.app/weapons/Deth_Machine_Rifle_Prime), [Раута](https://wfsim.app/weapons/Rauta), [Раута Прайм](https://wfsim.app/weapons/Rauta_Prime), [Реконифекс](https://wfsim.app/weapons/Reconifex), [Сагек Прайм](https://wfsim.app/weapons/Sagek_Prime), [Санкти Тигрис](https://wfsim.app/weapons/Sancti_Tigris), [Седо](https://wfsim.app/weapons/Cedo), [Седо Прайм](https://wfsim.app/weapons/Cedo_Prime), [Сикрон](https://wfsim.app/weapons/Cycron), [Сикрон Догмат](https://wfsim.app/weapons/Tenet_Cycron), [Синапс](https://wfsim.app/weapons/Synapse), [Синапс Кода](https://wfsim.app/weapons/Coda_Synapse), [Собек](https://wfsim.app/weapons/Sobek), [Собек Кува](https://wfsim.app/weapons/Kuva_Sobek), [Сома](https://wfsim.app/weapons/Soma), [Сома Прайм](https://wfsim.app/weapons/Soma_Prime), [Соникор](https://wfsim.app/weapons/Sonicor), [Спирекс Догмат](https://wfsim.app/weapons/Tenet_Spirex), [Споротрикс](https://wfsim.app/weapons/Sporothrix), [Споротрикс Кода](https://wfsim.app/weapons/Coda_Sporothrix), [Стабба](https://wfsim.app/weapons/Stubba), [Страдавар](https://wfsim.app/weapons/Stradavar), [Страдавар Прайм](https://wfsim.app/weapons/Stradavar_Prime), [Стран](https://wfsim.app/weapons/Strun), [Стран Прайм](https://wfsim.app/weapons/Strun_Prime), [Стран Призрак](https://wfsim.app/weapons/Strun_Wraith), [Супра](https://wfsim.app/weapons/Supra), [Супра Вандал](https://wfsim.app/weapons/Supra_Vandal), [Тазикор](https://wfsim.app/weapons/Tazicor), [Телос Болтор](https://wfsim.app/weapons/Telos_Boltor), [Тенора](https://wfsim.app/weapons/Tenora), [Тенора Прайм](https://wfsim.app/weapons/Tenora_Prime), [Тетра](https://wfsim.app/weapons/Tetra), [Тетра Догмат](https://wfsim.app/weapons/Tenet_Tetra), [Тетра Призма](https://wfsim.app/weapons/Prisma_Tetra), [Тигрис](https://wfsim.app/weapons/Tigris), [Тигрис Прайм](https://wfsim.app/weapons/Tigris_Prime), [Торид](https://wfsim.app/weapons/Torid), [Трумна](https://wfsim.app/weapons/Trumna), [Трумна Прайм](https://wfsim.app/weapons/Trumna_Prime), [Фаг](https://wfsim.app/weapons/Phage), [Фантазма](https://wfsim.app/weapons/Phantasma), [Фантазма Прайм](https://wfsim.app/weapons/Phantasma_Prime), [Федра](https://wfsim.app/weapons/Phaedra), [Феларкс](https://wfsim.app/weapons/Felarx), [Флактус](https://wfsim.app/weapons/Fluctus), [Фульмин](https://wfsim.app/weapons/Fulmin), [Фульмин Прайм](https://wfsim.app/weapons/Fulmin_Prime), [Фурис](https://wfsim.app/weapons/Furis), [Харпак](https://wfsim.app/weapons/Harpak), [Хек](https://wfsim.app/weapons/Hek), [Хек Кува](https://wfsim.app/weapons/Kuva_Hek), [Хигаса](https://wfsim.app/weapons/Higasa), [Хистрикс](https://wfsim.app/weapons/Hystrix), [Хистрикс Прайм](https://wfsim.app/weapons/Hystrix_Prime), [Хэлструм](https://wfsim.app/weapons/Helstrum), [Цестра](https://wfsim.app/weapons/Cestra), [Цианекс](https://wfsim.app/weapons/Cyanex), [Чаккхарр Кува](https://wfsim.app/weapons/Kuva_Chakkhurr), [Чжугэ](https://wfsim.app/weapons/Zhuge), [Чжугэ Прайм](https://wfsim.app/weapons/Zhuge_Prime), [Чистильщик](https://wfsim.app/weapons/Sweeper), [Чистильщик Прайм](https://wfsim.app/weapons/Sweeper_Prime), [Шиду](https://wfsim.app/weapons/Shedu), [Энкаус](https://wfsim.app/weapons/Enkaus), [Эолак](https://wfsim.app/weapons/Aeolak), [Эпитаф](https://wfsim.app/weapons/Epitaph), [Эпитаф Прайм](https://wfsim.app/weapons/Epitaph_Prime), [Юфона Прайм](https://wfsim.app/weapons/Euphona_Prime)

### W = 0.4 (Humanoid net 1.43× · 6 non-melee)

[Вектис](https://wfsim.app/weapons/Vectis), [Вектис Прайм](https://wfsim.app/weapons/Vectis_Prime), [Вулкар](https://wfsim.app/weapons/Vulkar), [Вулкар Призрак](https://wfsim.app/weapons/Vulkar_Wraith), [Снайптрон](https://wfsim.app/weapons/Snipetron), [Снайптрон Вандал](https://wfsim.app/weapons/Snipetron_Vandal)

### W = 0.5 (Humanoid net 1.33× · 89 non-melee)

[MK1-Кунаи](https://wfsim.app/weapons/MK1-Kunai), [Акболто](https://wfsim.app/weapons/Akbolto), [Акболто Прайм](https://wfsim.app/weapons/Akbolto_Prime), [Аквасто](https://wfsim.app/weapons/Akvasto), [Аквасто Прайм](https://wfsim.app/weapons/Akvasto_Prime), [Аклато](https://wfsim.app/weapons/Aklato), [Аклекс](https://wfsim.app/weapons/Aklex), [Аклекс Прайм](https://wfsim.app/weapons/Aklex_Prime), [Акмагнус](https://wfsim.app/weapons/Akmagnus), [Акмагнус Прайм](https://wfsim.app/weapons/Akmagnus_Prime), [Акрид](https://wfsim.app/weapons/Acrid), [Аксондол](https://wfsim.app/weapons/Aksondol), [Амбассадор](https://wfsim.app/weapons/Ambassador), [Арка Скиско](https://wfsim.app/weapons/Arca_Scisco), [Атодай](https://wfsim.app/weapons/Athodai), [Атодай Прайм](https://wfsim.app/weapons/Athodai_Prime), [Аттика](https://wfsim.app/weapons/Attica), [Баллистика](https://wfsim.app/weapons/Ballistica), [Баллистика Прайм](https://wfsim.app/weapons/Ballistica_Prime), [Болто](https://wfsim.app/weapons/Bolto), [Бёрстон](https://wfsim.app/weapons/Burston), [Бёрстон Прайм](https://wfsim.app/weapons/Burston_Prime), [Васто](https://wfsim.app/weapons/Vasto), [Васто Прайм](https://wfsim.app/weapons/Vasto_Prime), [Вельд](https://wfsim.app/weapons/Veldt), [Вэйкор Мэрлок](https://wfsim.app/weapons/Vaykor_Marelok), [Гримуар](https://wfsim.app/weapons/Grimoire), [Гринлок](https://wfsim.app/weapons/Grinlok), [Гринлок Призма](https://wfsim.app/weapons/Prisma_Grinlok), [Декс Сибарис](https://wfsim.app/weapons/Dex_Sybaris), [Зайлок](https://wfsim.app/weapons/Zylok), [Зайлок Прайм](https://wfsim.app/weapons/Zylok_Prime), [Закти](https://wfsim.app/weapons/Zakti), [Закти Прайм](https://wfsim.app/weapons/Zakti_Prime), [Катаболист](https://wfsim.app/weapons/Catabolyst), [Катаболист Кода](https://wfsim.app/weapons/Coda_Catabolyst), [Кракен](https://wfsim.app/weapons/Kraken), [Кракен Кува](https://wfsim.app/weapons/Kuva_Kraken), [Кунаи](https://wfsim.app/weapons/Kunai), [Кэллор](https://wfsim.app/weapons/Quellor), [Лато](https://wfsim.app/weapons/Lato), [Лато Вандал](https://wfsim.app/weapons/Lato_Vandal), [Лато Прайм](https://wfsim.app/weapons/Lato_Prime), [Латрон](https://wfsim.app/weapons/Latron), [Латрон Прайм](https://wfsim.app/weapons/Latron_Prime), [Латрон Призрак](https://wfsim.app/weapons/Latron_Wraith), [Лекс](https://wfsim.app/weapons/Lex), [Лекс Прайм](https://wfsim.app/weapons/Lex_Prime), [Ленц](https://wfsim.app/weapons/Lenz), [Ленц Призма](https://wfsim.app/weapons/Prisma_Lenz), [Летум](https://wfsim.app/weapons/Laetum), [Магнус](https://wfsim.app/weapons/Magnus), [Магнус Прайм](https://wfsim.app/weapons/Magnus_Prime), [Мосолон](https://wfsim.app/weapons/Mausolon), [Мэрлок](https://wfsim.app/weapons/Marelok), [Мятеж-848](https://wfsim.app/weapons/Riot-848), [Онос](https://wfsim.app/weapons/Onos), [Отчаяние](https://wfsim.app/weapons/Despair), [Пандеро](https://wfsim.app/weapons/Pandero), [Пандеро Прайм](https://wfsim.app/weapons/Pandero_Prime), [Плинкс](https://wfsim.app/weapons/Plinx), [Плинкс Догмат](https://wfsim.app/weapons/Tenet_Plinx), [Предвестник](https://wfsim.app/weapons/Knell), [Предвестник Прайм](https://wfsim.app/weapons/Knell_Prime), [Ракта баллистика](https://wfsim.app/weapons/Rakta_Ballistica), [Сепулькрум](https://wfsim.app/weapons/Sepulcrum), [Сибарис](https://wfsim.app/weapons/Sybaris), [Сибарис Прайм](https://wfsim.app/weapons/Sybaris_Prime), [Сикарус](https://wfsim.app/weapons/Sicarus), [Сикарус Прайм](https://wfsim.app/weapons/Sicarus_Prime), [Спира](https://wfsim.app/weapons/Spira), [Спира Прайм](https://wfsim.app/weapons/Spira_Prime), [Стефлос](https://wfsim.app/weapons/Steflos), [Стефлос Прайм](https://wfsim.app/weapons/Steflos_Prime), [Тайберон](https://wfsim.app/weapons/Tiberon), [Тайберон Прайм](https://wfsim.app/weapons/Tiberon_Prime), [Тайсис](https://wfsim.app/weapons/Tysis), [Тайсис Кода](https://wfsim.app/weapons/Coda_Tysis), [Телос Акболто](https://wfsim.app/weapons/Telos_Akbolto), [Торнбак](https://wfsim.app/weapons/Thornbak), [Фенмор](https://wfsim.app/weapons/Phenmor), [Феррокс](https://wfsim.app/weapons/Ferrox), [Феррокс Догмат](https://wfsim.app/weapons/Tenet_Ferrox), [Фусилай](https://wfsim.app/weapons/Fusilai), [Хаалву](https://wfsim.app/weapons/Haalvu), [Хико](https://wfsim.app/weapons/Hikou), [Хико Прайм](https://wfsim.app/weapons/Hikou_Prime), [Цингас](https://wfsim.app/weapons/Cyngas), [ЭФВ-8 Марс](https://wfsim.app/weapons/EFV-8_Mars)

### W = 1.0 (Humanoid net 1.00× · 27 non-melee)

[MK1-Парис](https://wfsim.app/weapons/MK1-Paris), [Акариус](https://wfsim.app/weapons/Akarius), [Акариус Прайм](https://wfsim.app/weapons/Akarius_Prime), [Акцельтра](https://wfsim.app/weapons/Acceltra), [Акцельтра Прайм](https://wfsim.app/weapons/Acceltra_Prime), [Вечерня](https://wfsim.app/weapons/Evensong), [Вулкакс](https://wfsim.app/weapons/Vulcax), [Дайкю](https://wfsim.app/weapons/Daikyu), [Дайкю Прайм](https://wfsim.app/weapons/Daikyu_Prime), [Кернунн](https://wfsim.app/weapons/Cernos), [Кернунн Прайм](https://wfsim.app/weapons/Cernos_Prime), [Ланка](https://wfsim.app/weapons/Lanka), [Митра](https://wfsim.app/weapons/Miter), [Муталист Кернунн](https://wfsim.app/weapons/Mutalist_Cernos), [Нунчаса](https://wfsim.app/weapons/Nunchasa), [Оптикор](https://wfsim.app/weapons/Opticor), [Оптикор Вандал](https://wfsim.app/weapons/Opticor_Vandal), [Парис](https://wfsim.app/weapons/Paris), [Парис Прайм](https://wfsim.app/weapons/Paris_Prime), [Перигаль](https://wfsim.app/weapons/Perigale), [Перигаль Прайм](https://wfsim.app/weapons/Perigale_Prime), [Пробоск Кернунн](https://wfsim.app/weapons/Proboscis_Cernos), [Ракта Кернунн](https://wfsim.app/weapons/Rakta_Cernos), [Рубико](https://wfsim.app/weapons/Rubico), [Рубико Прайм](https://wfsim.app/weapons/Rubico_Prime), [Синта](https://wfsim.app/weapons/Cinta), [Страх](https://wfsim.app/weapons/Dread)

### W = 1.5 (Humanoid net 0.80× · 1 non-melee)

[Нейтрализатор](https://wfsim.app/weapons/Neutralizer)

