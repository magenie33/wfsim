> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/es/mechanics/beam-weapons | Simulator: https://wfsim.app/es/mechanics/beam-weapons#beam-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/beam-weapons | Reuse: https://wfsim.app/es/reuse

# Armas de rayo

- **Tipo de disparo**: `Sostenido` (Continuo) — 1 pulso de daño cada `1 ÷ Cadencia de fuego` s
- **Economía de munición**: **0.5 munición/pulso** estándar · **1.0/pulso** en barras de carga Incarnon y rayos seleccionados
- **Curva de rampa**: Inicia en el mínimo del arma (normalmente **20%**), sube durante **0.6 s**, se mantiene **0.8 s** al cesar el fuego y decae en **1.2 s**
- **Regla de multidisparo**: Los rayos se fusionan en **1 pulso**: Directo `× M`, Estado `× M`, Crítico **1×** → **Los DoT escalan como `M²`**
- **Atravesar**: Cualquier esfera de daño terminal (`radio > 0`) fija la profundidad de Atravesar a **0**
- **Disparos a la cabeza**: Solo impactos directos del rayo principal y de Atravesar (esferas, cadenas y zarcillos se fijan al cuerpo)


> [!TLDR] Resumen rápido — 5 reglas que cambian cómo armas tus armas de rayo
> * **El multidisparo eleva tus DoT al cuadrado (`M²`)**: Los impactos adicionales de multidisparo se fusionan en un solo pulso, multiplicando tanto la tasa de efectos de estado (`× M`) como el daño base por efecto (`× M`). Para Calor, Toxina, Electricidad, Gas y Cortante, **3× de multidisparo produce 9× de DPS de DoT** (el triple que en un rifle convencional).
> * **El pulso 1 NO es un 20% fijo**: El reloj de rampa avanza `1 ÷ Cadencia de fuego` *antes* de que se resuelva el pulso 1, por lo que una mayor cadencia de fuego abre con un porcentaje menor en el primer pulso simplemente porque el pulso 1 impacta antes — y cada acumulación de DoT aplicada durante la rampa conserva de forma permanente ese daño reducido.
> * **Las recargas cortas nunca pierden rampa**: Dejar de disparar preserva el 100% de la rampa durante **0.8 s** por objetivo. **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (0.5 s de recarga) se mantiene al 100%; **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)** (2.0 s de recarga) se reinicia completamente en frío.
> * **Atravesar es inútil en rayos con esfera**: Cualquier rayo con radio de daño terminal (`radio > 0`) — incluidos **[Torid](https://wfsim.app/weapons/Torid) (Incarnon)**, **[Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)** y **[Catabolyst](https://wfsim.app/weapons/Catabolyst)** — fuerza la profundidad de Atravesar a **0**. Guarda los mods de Atravesar para encadenadores con `radio == 0` (**[Amprex](https://wfsim.app/weapons/Amprex)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Larkspur](https://wfsim.app/weapons/Larkspur)**).
> * **Longitud de rayo ≠ alcance de cadena**: **Alcance siniestro** / **Extensión ruinosa** solo amplían la longitud del rayo principal (y de los zarcillos de **[Ocucor](https://wfsim.app/weapons/Ocucor)**); **Tormenta de fuego** solo agranda las esferas terminales. Ninguno extiende la distancia de salto de cadena.

## Fórmulas clave

| Mecánica | Fórmula / Constante | Alcance y excepciones |
| --- | --- | --- |
| **Tasa de pulsos y munición** | `Pulsos/s = Cadencia de fuego` · `0.5 munición/pulso` | `1.0/pulso` en todas las barras Incarnon, **[Ignis](https://wfsim.app/weapons/Ignis)** base, **[Atomos](https://wfsim.app/weapons/Atomos)**, **[Nukor](https://wfsim.app/weapons/Nukor)** base, **[Verglas](https://wfsim.app/weapons/Verglas)**, disparo secundario de **[Basmu](https://wfsim.app/weapons/Basmu)** / **[Athodai](https://wfsim.app/weapons/Athodai)** |
| **Fracción de rampa del pulso `k`** | `R(k) = Mínimo + (1 - Mínimo) × min(1, k ÷ (CF × T_subida))` | Por defecto `Mínimo = 0.20`, `T_subida = 0.6 s`; `Mínimo = 1.0` omite la rampa (**[Furis](https://wfsim.app/weapons/Furis) Incarnon**, **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) secundaria**, **[Onos](https://wfsim.app/weapons/Onos) Incarnon**) |
| **Retención y decaimiento** | Retiene `0.8 s` tras inactividad → decaimiento lineal a `0` en `1.2 s` (`2.0 s` en total) | Reloj independiente por enemigo; disparar en pleno decaimiento activa un reinicio tibio |
| **Multidisparo fusionado** | Directo `× M` · Estado `× M` · Crítico `1×` → **DoT `× M²`** | Solo rayos exteriores en **[Phantasma](https://wfsim.app/weapons/Phantasma)** / **[Phage](https://wfsim.app/weapons/Phage)**: `1 + (B - 1) × (1 + MS)` |
| **Compuerta de Atravesar** | `radio > 0` ⇒ Profundidad de Atravesar fijada a `0` | La perforación infinita de cuerpos (**[Ignis](https://wfsim.app/weapons/Ignis)**, **[Phantasma](https://wfsim.app/weapons/Phantasma)**, **[Cortege](https://wfsim.app/weapons/Cortege)**, **[Onos](https://wfsim.app/weapons/Onos)**, **[Athodai](https://wfsim.app/weapons/Athodai)** secundario) es una propiedad aparte |

---

## 1. Cómo funciona un pulso de rayo

Un **arma de rayo** (disparo `Sostenido`) no dispara balas individuales. Mientras mantienes el gatillo, resuelve un pulso de daño cada `1 ÷ Cadencia de fuego` segundos y fusiona todos los rayos de multidisparo que acierten al mismo objetivo en un único pulso.

```text
Hold Trigger (1 tick every 1/FR s)
  -> Advance target ramp clock (+1/FR s), roll integer multishot M
  -> Merge M beams into 1 tick:
       * Direct damage  x M x Ramp
       * Status chance  x M  (can proc >1 stack/tick)
       * Crit chance    x 1  (single crit roll for the tick)
       * DoT base       x M x Ramp  --> Expected DoT scales as M^2
```

### Cadencia de fuego y economía de munición

* **Los pulsos por segundo** equivalen a la **Cadencia de fuego** modificada.
* **Pulsos por cargador** = `Capacidad de cargador ÷ Munición por pulso` (`0.5` en la mayoría de rayos; `1.0` en excepciones).
* **Los impactos secundarios son gratuitos**: las cadenas, esferas terminales y rayos de fijación automática consumen **0 munición extra**.
* **Excepciones de `1.0` munición/pulso**: **[Ignis](https://wfsim.app/weapons/Ignis)** base (**[Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)** usa `0.5`), **[Atomos](https://wfsim.app/weapons/Atomos)**, **[Nukor](https://wfsim.app/weapons/Nukor)** base, **[Basmu](https://wfsim.app/weapons/Basmu)** (disparo secundario), **[Athodai](https://wfsim.app/weapons/Athodai) / [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)** (disparo secundario), **[Verglas](https://wfsim.app/weapons/Verglas) / [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)** de centinela y **todas las barras de carga de rayo Incarnon**.

#### Ejemplo resuelto: Duración de cargador y barra de carga Incarnon

* **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)** (`0.5` munición/pulso): cargador de `90` ÷ `0.5` = `180` pulsos ÷ `12` CF = **`15.0 s`** de fuego continuo.
* **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)** (`1.0` munición/pulso): cargador de `80` ÷ `12` CF = **`6.67 s`** (no `13.33 s`).
* **[Torid](https://wfsim.app/weapons/Torid) (Incarnon)** (`1.0` carga/pulso): `170` de carga ÷ `8` CF = **`21.25 s`**. Las barras de carga Incarnon ignoran la Capacidad de cargador y la Eficiencia de munición (por ejemplo, la parte de eficiencia de munición de **Cruz primaria** no se aplica, aunque su bonificación de estado sí lo hace).


### Multidisparo fusionado y DoT de estado cuadráticos (`M²`)

En un rifle estándar, `3.0` de multidisparo dispara 3 balas separadas que tiran probabilidad crítica y de estado de forma independiente. En un rayo que golpea a un mismo objetivo, el multidisparo entero sorteado `M` (por ejemplo, `2.8` sortea `M = 2` el 20% de las veces y `M = 3` el 80%) **se fusiona en un solo pulso**:

| Estadística en el objetivo | Rifle estándar (`M` proyectiles) | Arma de rayo (1 pulso fusionado) |
| --- | :---: | :---: |
| **Daño directo** | `M` impactos × `1×` daño = **`M×`** | `1` impacto × `M×` daño = **`M×`** |
| **Efectos de estado / activación** | `M` tiradas × `PE` = **`M×`** | `1` pulso × `(M × PE)` = **`M×`** (`>100%` múltiples estados) |
| **Daño base por acumulación de DoT** | `1×` base de un proyectil | **`M×` base fusionada** |
| **DPS esperado de DoT (Calor/Toxina/Elec/Gas/Cortante)** | **`M×`** | **`M²`** (`×M` estados × `×M` base) |
| **Tiradas críticas** | `M` tiradas independientes | **1 tirada** para todo el pulso (misma media, mayor varianza) |

**Dos excepciones críticas de multidisparo:**
1. **Escopetas de rayo central (**[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, **[Phage](https://wfsim.app/weapons/Phage)**)**: El multidisparo escala **solo los rayos exteriores**, dejando fijo el rayo central:
   ```text
   Rayos reales = (Rayos base - 1) × (1 + Bonificación de multidisparo) + 1
   ```
2. **Los impactos de borde de esfera ignoran el multidisparo**: Los impactos directos del rayo principal, impactos con Atravesar, cadenas nacidas de impactos directos, rayos auto-fijados y cadenas de **[Boar](https://wfsim.app/weapons/Boar) Incarnon**, y los zarcillos de **[Ocucor](https://wfsim.app/weapons/Ocucor)** sí escalan con multidisparo. Los objetivos no directos atrapados en una **esfera de daño terminal (`radio > 0`)** — y cualquier cadena generada desde ellos — **no** escalan con multidisparo (solo `1×`).

> [!BUILD]
> El multidisparo es la estadística más valiosa en cualquier arma de rayo enfocada a DoT porque eleva el DPS de estado al cuadrado (`M²`). Incluso en **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, `+120%` de multidisparo pasa de `6` a `12` rayos (`2×`), lo cual sigue **cuadruplicando (`4×`)** el DPS de Calor a rampa completa.

#### Demostraciones resueltas: Escalado M² de Calor, Municiones del cazador y rayo central

**1. DoT de Calor en rifle vs. rayo (`100` base, `+100% Calor`, `30%` estado, `M = 3`)**
* **Rifle**: `3 × 30% = 0.9` estados × `100` daño por pulso (`100 × 0.5 × 2.0`) = **`90`** pulso esperado de Calor (`3×`).
* **Rayo**: `90%` estado fusionado (`0.9` estados) × `300` daño por pulso (`300 × 0.5 × 2.0`) = **`270`** pulso esperado de Calor (**`9×` — 3× superior al rifle**).

**2. Mods de estado forzado (Municiones del cazador, Hemorragia interna) con 100% crítico, `M = 3`, `30%` Cortante**
* **Rifle**: `3` tiradas × `30%` = `0.9` acumulaciones × `100` base = **`90`**.
* **Rayo**: `1` tirada fusionada × `30%` = `0.3` acumulaciones × `300` base fusionada = **`90`**.
* El DPS esperado es **idéntico**: los rayos simplemente generan menos efectos Cortantes, pero 3× más potentes.

**3. Rayo central con escalado solo exterior a `+120%` de multidisparo (`2.2×`)**
* **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (5 exteriores + 1 central): `5 × 2.2 + 1 =` **`12.0` rayos** (no `13.2`).
* **[Phage](https://wfsim.app/weapons/Phage)** (6 exteriores + 1 central): `6 × 2.2 + 1 =` **`14.2` rayos** (no `15.4`).


### Fórmulas exactas de daño directo y DoT por pulso

```text
Pulso directo = Daño mod. de un rayo × M × Rampa × Crítico × Parte × Facción × Final × Armadura/Res

Pulso DoT     = Daño base de un rayo × M × Rampa × Crítico × Parte × Facción
              × CoefEstado × (1 + ElemCoincidente%) × Facción × (1 + DañoEstado%)
```

| Término | Significado |
| --- | --- |
| `Daño base de un rayo` | Daño base del arma × mods de daño base únicamente (sin mods elementales) |
| `M` | Multidisparo entero sorteado para ese pulso |
| `Rampa` | Multiplicador de rampa actual del objetivo (`Mínimo` a `1.0`), **fijado permanentemente** en cada acumulación de DoT |
| `Crítico` | `1 + NivelCrít × (DañoCrít - 1)` (los críticos a la cabeza duplican el daño crítico: `1 + k × (2×DC - 1)`) |
| `CoefEstado` | `0.35` para Cortante · `0.50` para Calor, Toxina, Electricidad y Gas (`ElemCoincidente% = 0` para Cortante) |
| `Facción` | `1 + ModFacción + Rugido` — entra **dos veces (`F²`)** en los pulsos de DoT |

---

## 2. Ciclo de vida de la rampa de daño

La rampa de daño no es una simple barra de «20% → 100%». Es una **máquina de estados de 5 etapas rastreada de forma independiente en cada enemigo**:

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


### Etapa 1: Por qué el pulso 1 escala con la cadencia de fuego (Preavance)

Cuando un rayo toca a un objetivo nuevo, el primer pulso espera `1 ÷ Cadencia de fuego` segundos — y el motor **adelanta el reloj de rampa en `1 ÷ Cadencia de fuego` antes de resolver el pulso 1**:

```text
Progreso de rampa pulso k      = min(1, k ÷ (Cadencia de fuego × T_subida))
Multiplicador de rampa pulso k = Mínimo + (1 - Mínimo) × min(1, k ÷ (Cadencia de fuego × T_subida))
```

Aumentar la Cadencia de fuego reduce el *porcentaje* del pulso 1 únicamente porque este impacta antes (`0.066 s` frente a `0.156 s`). A lo largo de toda la ventana de `0.6 s` de subida, una cadencia mayor sigue conectando más pulsos e infligiendo más daño total.

#### Ejemplos resueltos: Primer pulso en Torid Incarnon y Phantasma Prime

**[Torid](https://wfsim.app/weapons/Torid) (Incarnon)** (`Mínimo = 20%`, `T_subida = 0.6 s`):
* **`6.4` CF** (intervalo `0.156 s`): `1 ÷ (6.4 × 0.6) = 26.04%` de progreso → Pulso 1 = **`40.8%`**.
* **`8.0` CF** (base, `0.125 s`): Pulso 1 **`36.7%`** → Pulso 2 **`53.3%`** → Pulso 3 **`70.0%`** → Pulso 4 **`86.7%`** → Pulso 5 (`0.625 s`) **`100.0%`**.
* **`15.2` CF** (`+90%` CF, `0.066 s`): `1 ÷ (15.2 × 0.6) = 10.96%` de progreso → Pulso 1 = **`28.8%`** (máximo en el pulso 10 a los `0.658 s`).

**[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (`Mínimo = 2%`, `T_subida = 0.6 s`):
* Base **`12` CF**: `1 ÷ 7.2 = 13.89%` → Pulso 1 = `2% + 98% × 13.89% =` **`15.61%`** (lo que explica el dato habitual de «~15% en el primer pulso»).
* Con mods **`24` CF**: `1 ÷ 14.4 = 6.94%` → Pulso 1 = **`8.81%`**.


### Etapa 2: Captura instantánea de los DoT de estado

Cada efecto de Calor, Toxina, Electricidad, Gas o Cortante aplicado durante la rampa **bloquea permanentemente el multiplicador de rampa de ese pulso** en su daño base. Alcanzar el 100% de rampa después nunca mejora las acumulaciones previas.

#### Ejemplo resuelto: Acumulación de Calor de Phantasma Prime durante la rampa

Base `12` CF, mínimo `2%`, daño base total `90`, `+90%` Calor:
* Pulso 1 (`0.083 s`, **`15.6%`**) → base de acumulación `14.05`
* Pulso 2 (`0.167 s`, **`29.2%`**) → base de acumulación `26.30`
* Pulso 4 (`0.333 s`, **`56.4%`**) → base de acumulación `50.80`
* Pulso 7 (`0.583 s`, **`97.3%`**) → base de acumulación `87.55`
* Pulso 8+ (`0.667 s`, **`100.0%`**) → base de acumulación `90.00`

Resultado: las primeras 10 acumulaciones de Calor aplicadas en frío pulsan por **`669–690`** en total (muy por debajo de los `855` a rampa completa), mientras que las *siguientes* 10 acumulaciones aplicadas al 100% añaden los **`+855`** completos (`687 → 1,542`).


### Etapas 3 y 4: Retención de gracia, decaimiento y reinicio tibio

Cuando se detiene el fuego (al recargar, esquivar o cambiar de blanco), el reloj del objetivo mide la **pausa inactiva**:

```text
inactividad = Tiempo de impacto actual - Último tiempo de impacto - (1 ÷ Cadencia de fuego)

Si inactividad ≤ Retención de gracia (0.8 s por defecto):
    progreso sin cambios  → 100% preservado (cero decaimiento)

Si inactividad > Retención de gracia:
    duración_decaimiento = T_subida × Divisor de decaimiento  (0.6 × 2 = 1.2 s por defecto; 2.0 s totales con retención)
    progreso = max(0, progreso_previo - (inactividad - Retención de gracia) ÷ duración_decaimiento)
```

Reanudar el fuego en mitad del decaimiento activa un **reinicio tibio** desde el progreso restante (más un preavance de `1 ÷ CF`):
* **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) (`0.5 s` de recarga)**: `inactividad ≈ 0.5 s ≤ 0.8 s` → reanuda al **100% de rampa sin pérdida alguna**.
* **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion) (`2.0 s` de recarga)**: `inactividad ≈ 2.0 s` agota tanto la retención de `0.8 s` como el decaimiento de `1.2 s` → reinicia en frío al **`31.1%`**.

### Etapa 5: Relojes independientes por objetivo en grupos

1. **Un reloj por enemigo**: Cada enemigo conserva su propio temporizador de rampa (las raras excepciones **[Tazicor](https://wfsim.app/weapons/Tazicor)** y el **disparo secundario de [Panthera](https://wfsim.app/weapons/Panthera)** comparten un único reloj global del rayo).
2. **Todas las partes de impacto comparten el reloj de ese enemigo**: El rayo principal, la esfera terminal, Atravesar y las cadenas avanzan el mismo temporizador en el Enemigo X.
3. **Las cadenas simultáneas solo avanzan el reloj una vez**: Incluso si 3 orígenes de cadena golpean al Enemigo B en el mismo pulso, el Enemigo B avanza un único paso `1 ÷ CF` — nunca 3×.
4. **La muerte destruye el reloj**: Los enemigos recién aparecidos siempre empiezan en frío con `progreso = 0`.

#### Línea de tiempo resuelta: Combate de 4 enemigos con Torid Incarnon (Reinicio tibio vs. en frío)

**Configuración**: **[Torid](https://wfsim.app/weapons/Torid) (Incarnon)** a `8` CF (`0.125 s/pulso`, `+20.83%` progreso/pulso), mínimo `20%`, subida `0.6 s`, retención `0.8 s`, decaimiento `1.2 s`.
**Objetivos**: **A** (impacto directo) · **B** (a `2 m`, dentro de la esfera de `2.3 m` + alcanzado por la cadena del `75%` de A) · **C** (a `5 m`, alcanzado por la cadena del `75%` de B) · **D** (a `12 m`, entra en el alcance del segundo salto del `56.25%` de B en `t = 0.750 s`).

| Tiempo y evento | Enemigo A (Directo) | Enemigo B (Esfera + Cadena) | Enemigo C (Cadena 75%) | Enemigo D (Llegada tardía) |
| --- | --- | --- | --- | --- |
| **`0.125 s` (Pulso 1)** Inicio de fuego en A | `20.8%` prog → **36.7%** | Doble golpe avanza **una vez** → **36.7%** (cadena `27.5%`) | `20.8%` prog → **36.7%** (`27.5%`) | Sin impactar |
| **`0.625 s` (Pulso 5)** Fuego sostenido | **100.0%** | **100.0%** | **100.0%** | Sin impactar |
| **`0.750 s` (Pulso 6)** Muere A; puntería pasa a B; entra D | **Muerto** (nuevo enemigo inicia en frío) | Pasa a objetivo principal; **mantiene 100.0%** | Mantiene **100.0%** (`75.0%`) | Inicio en frío → **36.7%** (`20.6%`) |
| **`1.250 s` (pausa `0.5 s`)** `inactividad = 0.375 s ≤ 0.8 s` | — | **Cero decaimiento → 100.0%** | **Cero decaimiento → 100.0%** | Cero decaimiento → `41.7%` prog → **53.3%** |
| **`2.750 s` (pausa `1.5 s`)** `-47.9%` decaimiento de prog | — | `52.1% + 20.8%` → **Tibio 78.3%** | **Tibio 78.3%** | `0% + 20.8%` → **En frío 36.7%** |

Tras exactamente la misma pausa de `1.5 s`, los enemigos B y C (a rampa completa) recuperan desde **78.3%** (vuelven al 100% en 2 pulsos), mientras que el enemigo D (que solo tenía 2 pulsos) cae hasta el mínimo de **36.7%**.


### Mínimos de rampa en las armas de rayo

| Mínimo base | Armas representativas | Parámetros especiales de curva (Por defecto: `0.6 s` subida / `0.8 s` retención / `1.2 s` decaimiento) |
| :---: | --- | --- |
| **100% (Sin rampa)** | **[Furis](https://wfsim.app/weapons/Furis) / [MK1-Furis](https://wfsim.app/weapons/MK1-Furis) (Incarnon)**, **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Secundaria)**, **[Onos](https://wfsim.app/weapons/Onos) (Incarnon)** | 100% del daño completo desde el pulso 1 |
| **2%** | **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** | Base `12` CF → **15.6%** Pulso 1 · `24` CF → **8.8%** Pulso 1 |
| **10%** | **[Panthera](https://wfsim.app/weapons/Panthera) / [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime) (Disparo secundario)** | `0.8 s` subida, `0 s` retención, reloj compartido en todo el rayo |
| **20%** | **[Torid](https://wfsim.app/weapons/Torid) (Incarnon)**, **[Boar](https://wfsim.app/weapons/Boar) (Incarnon)**, **[Amprex](https://wfsim.app/weapons/Amprex)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Nukor](https://wfsim.app/weapons/Nukor)**, **[Spectra](https://wfsim.app/weapons/Spectra) / [Spectra Vándalo](https://wfsim.app/weapons/Spectra_Vandal)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Ignis](https://wfsim.app/weapons/Ignis) / [Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)**, **[Ocucor](https://wfsim.app/weapons/Ocucor)**, **[Athodai](https://wfsim.app/weapons/Athodai) / [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime) (Secundario)**, **[Larkspur](https://wfsim.app/weapons/Larkspur) / [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)**, **[Verglas](https://wfsim.app/weapons/Verglas) / [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)** | El disparo secundario de **[Basmu](https://wfsim.app/weapons/Basmu)** usa `0.5 s` de subida (`1.0 s` decaimiento); **[Tazicor](https://wfsim.app/weapons/Tazicor)** usa reloj compartido en todo el rayo |
| **30%** | **[Embolist](https://wfsim.app/weapons/Embolist)** | Curva estándar de `0.6 s` |
| **40%** | **[Enkaus](https://wfsim.app/weapons/Enkaus)** | Curva estándar de `0.6 s` |
| **50%** | **[Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta)** | **`1.0 s` subida**, **`2.0 s` retención**, **`2.0 s` decaimiento** |
| **60% / 80%** | **[Convectrix](https://wfsim.app/weapons/Convectrix)** (Principal `60%` / Secundario `80%`) | Curva estándar de `0.6 s` |
| **70%** | **[Phage](https://wfsim.app/weapons/Phage)** | Mínimo más alto entre los rayos que aún tienen rampa |

> [!BUILD]
> Frente a enjambres que mueren en 1–2 pulsos, los rayos con mínimo bajo pasan la mayor parte del tiempo por debajo del 100%, lo que hace que **[Furis](https://wfsim.app/weapons/Furis) (Incarnon)** (mínimo del `100%`) y la rápida recarga de **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (`0.5 s ≤ 0.8 s` de retención) rindan muy por encima de su DPS en papel.

---

## 3. Alcance, Atravesar y selección de cadenas

### Corte estricto de alcance y decaimiento excepcional
* Casi todas las armas de rayo infligen **100% de daño** hasta su alcance máximo y caen de inmediato a **0** más allá de ese límite.
* **Excepciones con caída de daño por distancia**: **[Furis](https://wfsim.app/weapons/Furis) (Incarnon)** (caída lineal `10–16 m`) y **[Catabolyst](https://wfsim.app/weapons/Catabolyst) / [Catabolyst Coda](https://wfsim.app/weapons/Coda_Catabolyst)** (`9–19 m` hasta ~`2%`).
* **Alcance siniestro / Extensión ruinosa** solo amplían la longitud del rayo principal (y de los zarcillos de **[Ocucor](https://wfsim.app/weapons/Ocucor)**) — **nunca la distancia de salto de las cadenas**.

### Las dos reglas independientes de Atravesar

| Mecanismo | Cómo funciona | Armas afectadas |
| --- | --- | --- |
| **Compuerta de radio terminal (`radio > 0`)** | Fija la profundidad de Atravesar a **`0`**, anulando tanto el Atravesar innato como el de mods. | **[Torid](https://wfsim.app/weapons/Torid) (Incarnon)**, **[Ignis](https://wfsim.app/weapons/Ignis) / [Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)**, **[Glaxion Vándalo](https://wfsim.app/weapons/Glaxion_Vandal)**, **[Gaze](https://wfsim.app/weapons/gaze_primary) (Primaria)**, **[Catabolyst](https://wfsim.app/weapons/Catabolyst) / [Catabolyst Coda](https://wfsim.app/weapons/Coda_Catabolyst)**, **[Embolist](https://wfsim.app/weapons/Embolist)**, **[Cortege](https://wfsim.app/weapons/Cortege)**. (**[Boar](https://wfsim.app/weapons/Boar) Incarnon** también desactiva Atravesar.) |
| **Perforación infinita de cuerpos innata** | Bandera independiente de colisión que atraviesa cuerpos ilimitados sin usar profundidad de Atravesar (se detiene en muros salvo que `radio == 0` con Atravesar de terreno). | **[Ignis](https://wfsim.app/weapons/Ignis) / [Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)**, **[Cortege](https://wfsim.app/weapons/Cortege)**, **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, **[Onos](https://wfsim.app/weapons/Onos) (Incarnon)**, **[Athodai](https://wfsim.app/weapons/Athodai) / [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime) (Secundario)** (`+2 m` de Atravesar en terreno). |
| **Encadenamiento multiorigen con Atravesar (`radio == 0`)** | Los torsos humanoides miden ~`0.5 m` de grosor. Cada enemigo atravesado cuenta como **impacto directo** (recibe multidisparo, puede hacer disparo a la cabeza) y **genera su propio conjunto completo de cadenas**. | **[Amprex](https://wfsim.app/weapons/Amprex)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Larkspur](https://wfsim.app/weapons/Larkspur) / [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)**. |

### Límite de disparos a la cabeza
**Solo los impactos directos del rayo principal (incluido Atravesar) pueden hacer disparo a la cabeza** (el disparo secundario de **[Athodai](https://wfsim.app/weapons/Athodai) / [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)** está bloqueado en `1×`). Las esferas terminales, cadenas, rayos secundarios auto-fijados y zarcillos por baja se bloquean siempre al cuerpo.

### Reglas de trazado de cadenas
1. **Ignora terreno y línea de visión**: solo comprueba la distancia 3D de enemigo a enemigo contra el alcance del salto.
2. **Primero objetivos intactos, luego los más cercanos**: cuando varios orígenes encadenan en el mismo pulso, cada cadena prefiere enemigos aún no golpeados por ninguna cadena en ese pulso (empezando por el más cercano); solo si no quedan en alcance puede volver a golpear a uno ya alcanzado.
3. **Una misma cadena nunca retrocede sobre sí misma**: los impactos repetidos en un mismo objetivo solo pueden provenir de **orígenes distintos**.
4. **Con posiciones estáticas, el trazado es determinista**.

> [!BUILD]
> Nunca instales Atravesar en **[Torid](https://wfsim.app/weapons/Torid) (Incarnon)**, **[Boar](https://wfsim.app/weapons/Boar) (Incarnon)** o **[Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)**: no añade ningún origen de cadena. Por el contrario, **+2.2 m de Atravesar** en **[Amprex](https://wfsim.app/weapons/Amprex)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** o **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** puede triplicar el daño total en grupos al crear 3 orígenes directos independientes a través de enemigos alineados.

---

## 4. Los 6 arquetipos de armas de rayo

| Tipo | Mecánica de propagación | ¿Multidisparo secundario? | ¿Disparos a la cabeza? | ¿Mods de Atravesar? | Armas representativas |
| --- | --- | :---: | :---: | :---: | --- |
| **1. Directo / Ancho** | Rayo único (algunos con barrido ancho o perforación de cuerpos) | Solo principal | Solo principal | Sí | **[Furis](https://wfsim.app/weapons/Furis) (Incarnon)**, **[Synapse](https://wfsim.app/weapons/Synapse)**, **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**, **[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime) (Sec.)** |
| **2. Multirrayo innato** | `2–7` rayos se fusionan en un objetivo | Completo (2A) / Solo exterior (2B) | Solo principal | Sí | **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, **[Phage](https://wfsim.app/weapons/Phage)**, **[Convectrix](https://wfsim.app/weapons/Convectrix)**, **[Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta)**, **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Secundaria)** |
| **3. Esfera terminal** | Esfera `radio > 0` en el punto de contacto | **No** (borde `1×`) | Solo principal | **No** (`0`) | **[Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)**, **[Glaxion Vándalo](https://wfsim.app/weapons/Glaxion_Vandal)**, **[Gaze](https://wfsim.app/weapons/gaze_primary) (Primaria)**, **[Catabolyst](https://wfsim.app/weapons/Catabolyst)**, **[Embolist](https://wfsim.app/weapons/Embolist)** |
| **4. Encadenamiento** | Geométrico (4A), Fijo (4B) o Abanico (4C) | **Sí** (desde orígenes directos) | Solo principal | **Sí** | **[Amprex](https://wfsim.app/weapons/Amprex)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)**, **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Primaria)** |
| **5. Híbrido multiorigen** | Esfera + Cadenas (5A) o Auto-fijado + Cadenas (5B) | Directo/Fijado: **Sí** · Borde esfera: **No** | Solo retícula | **No** | **[Torid](https://wfsim.app/weapons/Torid) (Incarnon)**, **[Boar Prime](https://wfsim.app/weapons/Boar_Prime) (Incarnon)** |
| **6. Zarcillos por baja** | Las bajas generan rayos independientes al 100% | **Sí** | Solo principal | Sí | **[Ocucor](https://wfsim.app/weapons/Ocucor)** |

### Tipo 1: Rayos directos y anchos
* **Primarias**: **[Synapse](https://wfsim.app/weapons/Synapse) / [Synapse Coda](https://wfsim.app/weapons/Coda_Synapse)**, **[Rifle de Flujo](https://wfsim.app/weapons/Flux_Rifle)**, **[Glaxion](https://wfsim.app/weapons/Glaxion)** base, **[Enkaus](https://wfsim.app/weapons/Enkaus)**
* **Secundarias**: **[Furis](https://wfsim.app/weapons/Furis) / [MK1-Furis](https://wfsim.app/weapons/MK1-Furis) (Incarnon)** (barrido de `0.48 m` en [Furis](https://wfsim.app/weapons/Furis), rayo fino en MK1, caída `10–16 m`, **sin rampa**), **[Athodai](https://wfsim.app/weapons/Athodai) / [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime) (Disparo secundario)** (descarga de cargador de `1.6 m` / `4.0 m` de ancho, `2 m` de Atravesar de terreno + perforación infinita de cuerpos, cabeza `1×`), **[Gammacor](https://wfsim.app/weapons/Gammacor) / [Gammacor Synoid](https://wfsim.app/weapons/Synoid_Gammacor)**, **[Spectra](https://wfsim.app/weapons/Spectra) / [Spectra Vándalo](https://wfsim.app/weapons/Spectra_Vandal)**, **[Cycron](https://wfsim.app/weapons/Cycron)** base (batería), **[Nukor](https://wfsim.app/weapons/Nukor)** base
* **Centinela / Archcañón**: **[Verglas](https://wfsim.app/weapons/Verglas) / [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**, **[Artax](https://wfsim.app/weapons/Artax)**, **[Cortege](https://wfsim.app/weapons/Cortege)** (perforación infinita de cuerpos)

### Tipo 2: Armas multirrayo innatas fusionadas
* **2A · Escalado completo**: **[Quanta](https://wfsim.app/weapons/Quanta) / [Quanta Vándalo](https://wfsim.app/weapons/Quanta_Vandal) / [Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta)** (`2` rayos, alcance `50 m`), **[Convectrix](https://wfsim.app/weapons/Convectrix)** (`2` rayos Cortantes, mínimo `60% / 80%`, `45%` de estado), **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Kitgun secundaria)** (`5` zarcillos autobuscadores, `1 m` Atravesar, **sin rampa**; reparte su probabilidad de estado base entre los 5 zarcillos — p. ej. `39% → 7.8%` cada uno; el multidisparo añadido no diluye el estado por zarcillo).
* **2B · Excepción de rayo central solo exterior**: **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (`5` exteriores + `1` central = `6`, perforación infinita de cuerpos, mínimo `2%`), **[Phage](https://wfsim.app/weapons/Phage)** (`6` exteriores + `1` central = `7`, Viral innato, mínimo `70%`).

### Tipo 3: Rayos de esfera de daño terminal
Genera una zona esférica (`radio > 0`) en el impacto o al alcance máximo: no es una explosión separada, carece de caída radial, el objetivo directo solo recibe 1 impacto, los objetivos en el borde de la esfera **no reciben multidisparo ni disparos a la cabeza**, Atravesar queda fijado a **`0`**, escala con **Tormenta de fuego / Tormenta de fuego Prime** y **Compresión primaria tiene 0% de efecto**.
* **Armas**: **[Ignis](https://wfsim.app/weapons/Ignis) / [Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)** (esfera de `3.0 m` + perforación infinita de cuerpos), **[Glaxion Vándalo](https://wfsim.app/weapons/Glaxion_Vandal)** (`2.0 m`), **[Gaze](https://wfsim.app/weapons/gaze_primary) (Primaria)** (`3.0 m`), **[Catabolyst](https://wfsim.app/weapons/Catabolyst) / [Catabolyst Coda](https://wfsim.app/weapons/Coda_Catabolyst)** (`0.7 m` + fuerte caída por distancia + granada al recargar), **[Embolist](https://wfsim.app/weapons/Embolist)** (`1.0 m`, mínimo `30%`).

### Tipo 4: Rayos encadenados

| Subtipo | Regla de cadena | Armas y parámetros exactos |
| --- | --- | --- |
| **4A · En serie geométrico** | El salto `k` inflige `factor^k` del origen | **[Amprex](https://wfsim.app/weapons/Amprex)** (`3` saltos / `10 m` / `50%`: `50→25→12.5%`) · **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)** (`3` / `8 m` / `50%`) · **[Atomos](https://wfsim.app/weapons/Atomos)** (`3` / `7 m` / `75%`) · **[Larkspur](https://wfsim.app/weapons/Larkspur) / [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)** (`3` / `6 m` / `80%`; `30 m` en Archwing) · **[Gaze](https://wfsim.app/weapons/gaze_primary) (Secundaria)** (`2` / `5 m` / `20%`, `1 m` Atravesar) · **[Basmu](https://wfsim.app/weapons/Basmu)** Sec. (`2` rayos + `5` / `7 m` / `50%`) · **[Tazicor](https://wfsim.app/weapons/Tazicor)** (`3` / `5 m`) |
| **4B · En serie de razón fija** | Cada salto inflige un **% fijo** (sin componerse) | **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** (`2` saltos / `9 m` / **`50%`** fijo cada uno) · **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** (`2` saltos / `8 m` / **`60%`** fijo cada uno, `1 m` Atravesar innato + batería) |
| **4C · Bifurcación en abanico** | Se bifurca simultáneamente desde el objetivo principal | **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Kitgun primaria)** (`3` bifurcaciones simultáneas en `6 m`, cada una al **`70%`** fijo) |

### Tipo 5: Encadenamiento híbrido multiorigen
* **5A · Esfera + Cadenas**: **[Torid](https://wfsim.app/weapons/Torid) (Incarnon)** — cada enemigo dentro de la esfera terminal de `2.3 m` genera su propia cadena independiente de 5 saltos.
* **5B · Auto-fijado + Cadenas**: **[Boar](https://wfsim.app/weapons/Boar) / [Boar Prime](https://wfsim.app/weapons/Boar_Prime) (Incarnon)** — fija hasta **3 objetivos** en un cono de `10°`, y cada uno encadena **2 saltos** (`10 m`, `80%` geométrico) hasta alcanzar **9 objetivos/pulso**.

### Tipo 6: Rayos independientes generados por baja
* **[Ocucor](https://wfsim.app/weapons/Ocucor)**: Cada baja válida genera un **zarcillo de energía 100% independiente** (hasta `4`, adquisición `40°` / retención `60°`, alcance `20 m`, escala con **Extensión ruinosa** y multidisparo, no puede dar disparo a la cabeza; se borran al recargar o vaciar el cargador). Contra un único objetivo, los zarcillos curvados son meramente visuales (**0 daño extra, 0 estado extra**).

> [!NOTE] Armas de disparo continuo atípicas
> **[Onos](https://wfsim.app/weapons/Onos) (Incarnon)** dispara de forma continua proyectiles físicos (`5 m` Atravesar + perforación infinita de cuerpos, sin rampa). El **disparo secundario de [Panthera](https://wfsim.app/weapons/Panthera) / [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime)** proyecta una hoja de sierra suspendida (mínimo `10%`, `0.8 s` de subida, reloj compartido del rayo). Ninguna sigue las reglas estándar de cadenas o esferas de rayo.

---

## 5. Análisis de armas emblemáticas

### Torid (Incarnon) — Geometría Esfera × Cadena y GunCO opuesto

* **Forma base (Granada + Nube)**: `100` Toxina en impacto directo + nube de `3 m` (`40` Toxina/s × `10 s`); varias granadas **acumulan nubes independientes**. **5 impactos directos** llenan la barra Incarnon de `170` (`34`/impacto; cuentan los proyectiles de multidisparo, no las nubes; no requiere disparos a la cabeza).
* **Forma Incarnon (Rayo)**: `51` Toxina · `29%` PC · `3.1×` DC · `39%` PE · `8` CF · `1.0` carga/pulso (`21.25 s` de barra) · `37 m` alcance · `20%` mínimo (**`36.7%`** en pulso 1 a `8` CF) · Atravesar **desactivado**.
* **Cinco peculiaridades clave**:
  1. **Reglas opuestas de GunCO**: La Forma base (granada + nube) es **multiplicativa** e **incluye el daño base plano de Evolución II**. El rayo Incarnon es **aditivo** y **excluye el daño base plano de Evolución II** (reduciendo a la mitad la ganancia porcentual de GunCO sobre el panel pos-Evolución).
  2. **Evolución II Plentiful Mayhem**: Escala el multidisparo adicional por `1.6×` (`3.3` MS de panel → `1 + 2.3 × 1.6 = 4.68` MS efectivo; ~`2.01×` DoT), mientras consume ~`3.3` de carga/pulso (~`6.4 s` de barra).
  3. **Atravesar bloqueado en `0`** por la compuerta de la esfera de `2.3 m`.
  4. **Exclusiones de mods**: No puede equipar **Alcance siniestro / Haz de combustión**; **Compresión primaria** funciona al `100%` en nubes de Forma base y al **`0%`** en modo rayo Incarnon.
  5. **Ventajas de cargador**: El `+3` MS del último disparo de Evolución II Final Fusillade y el `+9` de cargador de Evolución III Extended Volley solo aplican a la Forma base.

#### Geometría y cálculo de GunCO resueltos para Torid (Incarnon)

**1. Esfera de `2.3 m` × Cadenas independientes de 5 saltos (`7 m`, `75%` geométrico)**
Un origen completo de 5 saltos suma `1 + 0.75 + 0.75² + 0.75³ + 0.75⁴ + 0.75⁵ =` **`3.288×`** (6 impactos). Usando un radio de torso enemigo de `0.25 m` (`alcance = esfera + 0.25 m`):
* **Un solo objetivo**: siempre `1` impacto (**`1.00×`**); los mods de radio explosivo no hacen nada.
* **Cuadrícula `3×3` con separación de `3.0 m` (sin mod de radio)**: alcance `2.55 m < 3.0 m` → **`1` origen** (`6` impactos, **`3.29×`**).
* **Misma cuadrícula con Tormenta de fuego (`+24%`) / Tormenta de fuego Prime (`+44%`)**: alcance `3.10 m` / `3.56 m > 3.0 m` → captura **`4` orígenes** (`24` impactos, **`13.15×`** — ganancia exacta de **`4.00×`**). Con separación de `2.34 m`, `+44%` alcanza **`6` orígenes** (`36` impactos, **`19.73×`**).
* **Reparto de multidisparo a `3×` MS**: Solo el 1 origen de impacto directo + sus 5 cadenas (`6` impactos) reciben `3×` multidisparo (`9×` DoT); los 3 orígenes del borde de esfera + sus 15 cadenas (`18` impactos) se quedan en **`1×`**.

**2. GunCO aditivo excluyendo Evolución II Final Fusillade (`+51` base)**
El panel muestra `102` (`51 + 51`); un crítico sin buffs (`3.1×`) marca `316`. Con 1 acumulación (`+40%`) y 1 tipo de estado, el impacto marca **`380`** = `(102 + 51 × 0.4) × 3.1` (y no `443` como si escalara los `102`).


### Phantasma Prime — Mínimo del 2%, recarga tibia y rayo central
* `6` rayos innatos (`5` exteriores + `1` central), `15` daño/rayo (`90` total), `22.2%` PE/rayo, `12` CF, `0.5` munición/pulso (`11` cargador = `1.83 s`), **`0.5 s` de recarga**, perforación infinita de cuerpos, **mínimo del `2%`**.
* Como `0.5 s ≤ 0.8 s` de retención de gracia, recargar contra el mismo objetivo preserva el **100% de rampa**; la rampa solo cae a `15.6%` sobre un enemigo nuevo.

#### Ejemplo paso a paso: Phantasma Prime con +120% de multidisparo (Cámara infernal)

1. **Pulso 1 a `12` CF**: `2% + 98% × (1 ÷ 7.2) =` **`15.61%`** → con `+90%` Calor, el efecto de Calor del pulso 1 pulsa por **`13`** frente a **`85.5`** a rampa completa.
2. **Al añadir `+120%` de multidisparo**: el escalado solo exterior da `5 × 2.2 + 1 =` **`12.0` rayos** (`2×` exacto). El estado por pulso se duplica a `266.4%`, el Calor por acumulación a rampa completa se duplica a `171.0` y el DPS de Calor a rampa completa salta **`4.0×`**.


### Nukor Kuva vs. Amprex — Cadenas fijas vs. geométricas y Atravesar
* **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor) (Cadena fija)**: `2` saltos / `9 m` / **`50%`** fijo cada uno → total en 3 objetivos `100% + 50% + 50% =` **`200%`** (el salto 2 nunca baja al `25%`), además de `5.0×` DC, `50%` PE y el estado oculto permanente **Microondas** (cuenta para GunCO).
* **[Amprex](https://wfsim.app/weapons/Amprex) (Geométrica + acumulación de Atravesar)**: `3` saltos / `10 m` / `50%` geométrico → total de un origen `100% + 50% + 25% + 12.5% =` **`187.5%`**. Con **`+2.2 m` de Atravesar** perforando a 3 humanoides alineados (`0.5 m` cada uno), los 3 se convierten en orígenes directos de cadena → **`562.5%`** total (**[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** y **[Larkspur](https://wfsim.app/weapons/Larkspur) / [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)** siguen exactamente la misma regla).

### Boar Prime (Incarnon) vs. Ocucor — Auto-fijado vs. zarcillos por baja

| Dimensión | [Boar Prime](https://wfsim.app/weapons/Boar_Prime) (Incarnon) | [Ocucor](https://wfsim.app/weapons/Ocucor) |
| --- | --- | --- |
| **Activación** | Inmediata; cero bajas requeridas | `1` zarcillo por baja válida (máx. `4`); se limpia al recargar / vaciar cargador |
| **Un solo objetivo** | Solo `1` rayo principal | Solo `1` rayo principal (los zarcillos curvados son visuales — **`0` daño/estado extra**) |
| **Múltiples objetivos** | Fija `3` objetivos (`10°`), cada uno encadena `2` saltos (`10 m`, `80%` geo.) → hasta **`9` objetivos** (pico `7.32×`) | `4` zarcillos golpean a **`5` objetivos** (`40°`) al `100%` cada uno (sin cadenas) |
| **Multidisparo y disparos a la cabeza** | Los `3` rayos y cadenas escalan con MS; **solo el objetivo en retícula** hace disparo a la cabeza | Los `4` zarcillos escalan con MS, **sin disparos a la cabeza**; las bajas del rayo principal y cualquier estado generan zarcillos (las bajas directas de zarcillos no) |
| **Atravesar** | **Desactivado** | Funciona en el rayo principal |

### Ignis Fantasma vs. Vermisplicer (Primaria / Secundaria)
* **[Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)**: Perforación infinita de cuerpos a lo largo de `27 m` (los cuerpos atravesados reciben multidisparo) + esfera terminal sin caída de `3.0 m` (`30 m` de alcance; el borde ignora MS y disparos a la cabeza); profundidad de Atravesar fijada a **`0`** por la compuerta de radio de `3 m` (no atraviesa muros, los mods de Atravesar no hacen nada).
* **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Primaria)** (Tipo 4C): mínimo del `20%` (`0.6 s` de subida); se bifurca hasta en `3` rayos al `70%` fijo en `6 m`.
* **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Secundaria)** (Tipo 2A): **Sin rampa (mínimo `100%`)**, `5` zarcillos autobuscadores + `1 m` Atravesar; divide su probabilidad de estado base entre los 5 zarcillos (`39% → 7.8%` cada uno; el multidisparo de mods no diluye el estado por zarcillo).

---

## 6. Referencia rápida de armas de rayo populares

> [!NOTE]
> El **Pulso 1 base** usa `Mínimo + (1 - Mínimo) × min(1, 1 ÷ (CF base × T_subida))` y varía dinámicamente con la Cadencia de fuego modificada.

| Arma | Tipo | CF base | Mun./Pulso | Mínimo → Pulso 1 base | Propagación de área | ¿Mods de Atravesar? | Rasgo clave |
| --- | --- | :---: | :---: | :---: | --- | :---: | --- |
| **[Torid](https://wfsim.app/weapons/Torid) (Incarnon)** | 5A | 8 | 1.0 (barra) | 20% → **36.7%** | Esfera `2.3 m`; cada enemigo encadena 5 saltos (`7 m`, 75%) | **No** | Esfera escala con Tormenta de fuego; GunCO aditivo excluye Evo II |
| **[Boar Prime](https://wfsim.app/weapons/Boar_Prime) (Incarnon)** | 5B | 8 | 1.0 (barra) | 20% → **36.7%** | Auto-fijado `10°` a 3; cada uno encadena 2 saltos (`10 m`, 80%) | **No** | Los 3 rayos y cadenas reciben MS; solo retícula hace disparo a la cabeza |
| **[Ocucor](https://wfsim.app/weapons/Ocucor)** | 6 | 12 | 0.5 | 20% → **31.1%** | Hasta 4 × 100% zarcillos por baja (`40°`, `20 m`) | Sí | Zarcillos reciben MS, sin cabeza; se borran al recargar/vaciar |
| **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** | 2B | 12 | 0.5 | **2%** → **15.6%** | Perforación infinita de cuerpos innata | Sí (muros) | 5 ext. + 1 central = 6 rayos; recarga `0.5 s` mantiene 100% rampa |
| **[Phage](https://wfsim.app/weapons/Phage)** | 2B | 12 | 0.5 | **70%** → **74.2%** | Rayos convergentes al apuntar | Sí | 6 ext. + 1 central = 7 rayos; Viral innato; mínimo más alto |
| **[Convectrix](https://wfsim.app/weapons/Convectrix)** | 2A | 12 / 16 | 0.5 | **60%/80%** → **65.6%/82.1%** | Ninguna (`0.6 m` Atravesar innato) | Sí | 2 rayos centrados en Cortante, `45%` de estado base |
| **[Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta)** | 2A | 10 | 0.5 | **50%** → **55.0%** | Ninguna (`50 m`, mayor alcance estándar) | Sí | 2 rayos; `1.0 s` subida, `2.0 s` retención de gracia |
| **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** | 4B | 10 | 0.5 | 20% → **33.3%** | 2 saltos / `9 m` / **50%** fijo | Sí | `5.0×` DC; Microondas oculto cuenta para GunCO |
| **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** | 4B | 12 | 0.5 | 20% → **31.1%** | 2 saltos / `8 m` / **60%** fijo | Sí (`1 m`) | Batería recargable; encadenamiento multiorigen con Atravesar |
| **[Amprex](https://wfsim.app/weapons/Amprex)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 saltos / `10 m` / 50% geo. | Sí | Encadenamiento multiorigen con Atravesar |
| **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 saltos / `8 m` / 50% geo. | Sí | Encadenamiento multiorigen con Atravesar; recarga `2.0 s` vacía toda la rampa |
| **[Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 saltos / `6 m` / 80% geo. (`50 m`) | Sí | Archcañón (`30 m` cadena en Archwing); multiorigen con Atravesar |
| **[Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)** | 3 | 8 | 0.5 | 20% → **36.7%** | Esfera `3.0 m` + perforación infinita de cuerpos | **No** | Bandera aparte de perforación; Tormenta de fuego funciona; Compresión 0% |
| **[Catabolyst](https://wfsim.app/weapons/Catabolyst) / [Catabolyst Coda](https://wfsim.app/weapons/Coda_Catabolyst)** | 3 | 12 | 0.5 | 20% → **31.1%** | Esfera `0.7 m` + caída `9–19 m` + granada | **No** | El radio de `0.7 m` fija Atravesar a `0` |
| **[Furis](https://wfsim.app/weapons/Furis) (Incarnon)** | 1 | 12 | 1.0 (barra) | **100% (Sin rampa)** | Barrido ancho `0.48 m` (caída `10–16 m`) | Sí | 100% daño en Pulso 1; GunCO aditivo excluye Evo II |
| **[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime) (Sec.)** | 1 | 12 | 1.0 | 20% → **31.1%** | Ancho `4.0 m` + perforación infinita de cuerpos (`16 m`) | Sí (`2 m`) | Descarga de cargador; multiplicador de cabeza fijado en `1×` |
| **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Pri./Sec.)** | 4C / 2A | 12 | 0.5 | Pri. 20%→31.1% / Sec. **100%** | Pri.: 3 × 70% bifurcaciones (`6 m`); Sec.: 5 zarcillos | Sí (Sec. `1 m`) | Secundaria sin rampa; 5 zarcillos reparten el estado base |
| **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)** | 1 | 12 | **1.0** | 20% → **31.1%** | Ninguna | Sí | `1.0` munición/pulso; el Centinela apunta al cuerpo (`0` disparos a la cabeza) |

---

## 7. Mitos comunes vs. Realidad

> [!MYTH]
> **Myth**: El pulso 1 es siempre un 20% fijo (o 15% en [Phantasma](https://wfsim.app/weapons/Phantasma)), y soltar el gatillo reinicia la rampa al instante.
> **Reality**: El reloj de rampa preavanza `1 ÷ Cadencia de fuego` antes de resolver el pulso 1, por lo que el pulso 1 varía dinámicamente con la Cadencia de fuego (el mínimo real de **[Phantasma](https://wfsim.app/weapons/Phantasma)** es `2%`, dando `15.6%` solo a `12` CF). Dejar de disparar mantiene el 100% de rampa durante `0.8 s` por objetivo antes de decaer linealmente.

> [!MYTH]
> **Myth**: El multidisparo escala las armas de rayo de forma lineal igual que en los rifles.
> **Reality**: Los impactos directos y la cantidad de efectos escalan linealmente (`M`), pero el multidisparo fusionado también multiplica por `M` el daño base de cada efecto, haciendo que los DoT (Calor/Toxina/Electricidad/Gas/Cortante) escalen de forma **cuadrática (`M²`)**. Excepciones: el rayo central de **[Phantasma](https://wfsim.app/weapons/Phantasma)**/**[Phage](https://wfsim.app/weapons/Phage)** y los impactos de borde de esfera terminal no escalan.

> [!MYTH]
> **Myth**: Municiones del cazador es más débil en armas de rayo porque solo tira una vez por pulso.
> **Reality**: Cada pulso fusionado tira el 30% una sola vez, pero cualquier efecto Cortante hereda el daño base fusionado `M×`, entregando exactamente el mismo DPS esperado a largo plazo que las armas estándar.

> [!MYTH]
> **Myth**: Los mods de longitud de rayo o de radio explosivo amplían la distancia de salto de las cadenas.
> **Reality**: **Alcance siniestro / Extensión ruinosa** solo amplían la longitud del rayo principal (y de los zarcillos de **[Ocucor](https://wfsim.app/weapons/Ocucor)**); **Tormenta de fuego** solo agranda las esferas de daño terminal. Ninguno amplía el alcance de salto de las cadenas.

> [!MYTH]
> **Myth**: Atravesar permite que cualquier rayo encadenado perfore enemigos para crear orígenes de cadena adicionales.
> **Reality**: Cualquier rayo con `radio > 0` fija Atravesar a `0` (incluidos **[Torid](https://wfsim.app/weapons/Torid) Incarnon**, **[Catabolyst](https://wfsim.app/weapons/Catabolyst)** e **[Ignis](https://wfsim.app/weapons/Ignis)**), y **[Boar](https://wfsim.app/weapons/Boar) Incarnon** también desactiva Atravesar. Solo los encadenadores con `radio == 0` (**[Amprex](https://wfsim.app/weapons/Amprex)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Larkspur](https://wfsim.app/weapons/Larkspur)**) ganan orígenes de cadena adicionales con Atravesar.

> [!MYTH]
> **Myth**: La Forma base y la Forma Incarnon de [Torid](https://wfsim.app/weapons/Torid) usan la misma regla de Sobrecarga de condición (GunCO).
> **Reality**: Son exactamente opuestas: la Forma base (granada + nube) es **multiplicativa** e incluye el daño base plano de Evolución II; la Forma Incarnon (rayo) es **aditiva** y excluye el daño base plano de Evolución II.

## Appendix: Complete Continuous Beam Weapon Index

| Weapon | Slot | Base FR | Ammo/Tick | Base Floor → Base Tick 1 |
| --- | :---: | :---: | :---: | :---: |
| [Cortege](https://wfsim.app/weapons/Cortege) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [Larkspur](https://wfsim.app/weapons/Larkspur) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [Artax](https://wfsim.app/weapons/Artax) | Companion | 16.67 | 0.5 | 20% → 28.0% |
| [Tazicor](https://wfsim.app/weapons/Tazicor) | Companion | 12 | 0.5 | 20% → 31.1% |
| [Verglas](https://wfsim.app/weapons/Verglas) | Companion | 12 | 1 | 20% → 31.1% |
| [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime) | Companion | 12 | 1 | 20% → 31.1% |
| [Lizzie](https://wfsim.app/weapons/Lizzie) | Exalted | 12 | 0.5 | 20% → 31.1% |
| [Amprex](https://wfsim.app/weapons/Amprex) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Basmu（次要射线）](https://wfsim.app/weapons/Basmu) | Primary | 12 | 1 | 20% → 33.3% |
| [Boar](https://wfsim.app/weapons/Boar) | Primary | 7.5 | 1 | 20% → 37.8% |
| [Boar Prime](https://wfsim.app/weapons/Boar_Prime) | Primary | 8 | 1 | 20% → 36.7% |
| [Convectrix](https://wfsim.app/weapons/Convectrix) | Primary | 12 | 0.5 | 60% → 65.6% |
| [Convectrix（次要）](https://wfsim.app/weapons/Convectrix) | Primary | 16 | 0.5 | 80% → 82.1% |
| [Enkaus](https://wfsim.app/weapons/Enkaus) | Primary | 12 | 0.5 | 40% → 48.3% |
| [Gaze](https://wfsim.app/weapons/gaze_primary) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Glaxion](https://wfsim.app/weapons/Glaxion) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Glaxion Vándalo](https://wfsim.app/weapons/Glaxion_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Ignis](https://wfsim.app/weapons/Ignis) | Primary | 8 | 1 | 20% → 36.7% |
| [Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith) | Primary | 8 | 0.5 | 20% → 36.7% |
| [Panthera Prime（次要）](https://wfsim.app/weapons/Panthera_Prime) | Primary | 2 | 1 | 10% → 66.2% |
| [Panthera（次要）](https://wfsim.app/weapons/Panthera) | Primary | 2 | 1 | 10% → 66.2% |
| [Phage](https://wfsim.app/weapons/Phage) | Primary | 12 | 0.5 | 70% → 74.2% |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Primary | 12 | 0.5 | 2% → 15.6% |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Primary | 12 | 0.5 | 2% → 15.6% |
| [Quanta](https://wfsim.app/weapons/Quanta) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta) | Primary | 10 | 0.5 | 50% → 55.0% |
| [Quanta Vándalo](https://wfsim.app/weapons/Quanta_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Rifle de Flujo](https://wfsim.app/weapons/Flux_Rifle) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Synapse](https://wfsim.app/weapons/Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Synapse Coda](https://wfsim.app/weapons/Coda_Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Torid](https://wfsim.app/weapons/Torid) | Primary | 8 | 1 | 20% → 36.7% |
| [Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Athodai Prime（次要）](https://wfsim.app/weapons/Athodai_Prime) | Secondary | 12 | 1 | 20% → 31.1% |
| [Athodai（次要）](https://wfsim.app/weapons/Athodai) | Secondary | 12 | 1 | 20% → 31.1% |
| [Atomos](https://wfsim.app/weapons/Atomos) | Secondary | 8 | 1 | 20% → 36.7% |
| [Catabolyst](https://wfsim.app/weapons/Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Catabolyst Coda](https://wfsim.app/weapons/Coda_Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Cycron](https://wfsim.app/weapons/Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Embolist](https://wfsim.app/weapons/Embolist) | Secondary | 8 | 0.5 | 30% → 44.6% |
| [Furis](https://wfsim.app/weapons/Furis) | Secondary | 12 | 1 | 100% |
| [Gammacor](https://wfsim.app/weapons/Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Gammacor Synoid](https://wfsim.app/weapons/Synoid_Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Gaze](https://wfsim.app/weapons/gaze_secondary) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [MK1-Furis](https://wfsim.app/weapons/MK1-Furis) | Secondary | 12 | 1 | 100% |
| [Nukor](https://wfsim.app/weapons/Nukor) | Secondary | 10 | 1 | 20% → 33.3% |
| [Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor) | Secondary | 10 | 0.5 | 20% → 33.3% |
| [Ocucor](https://wfsim.app/weapons/Ocucor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Onos](https://wfsim.app/weapons/Onos) | Secondary | 2 | 1 | 100% |
| [Spectra](https://wfsim.app/weapons/Spectra) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Spectra Vándalo](https://wfsim.app/weapons/Spectra_Vandal) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Vermisplicer](https://wfsim.app/weapons/vermisplicer_secondary) | Secondary | 12 | 0.5 | 100% |
