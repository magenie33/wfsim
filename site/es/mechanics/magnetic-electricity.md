> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/es/mechanics/magnetic-electricity | Simulator: https://wfsim.app/es/mechanics/magnetic-electricity#magnetic-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/magnetic-electricity | Reuse: https://wfsim.app/es/reuse

# Estados Magnético y Electricidad

- **Elementos cubiertos**: **Magnético** (Frío + Electricidad) · **Electricidad** (Primario) · **Gas** (modelo de bolsa radial compartida)
- **Reloj de Electricidad / Gas**: Primer pulso instantáneo a los **0 s** (`t = 0..5 s`, **6 pulsos**), pulso fusionado con **temporizadores independientes de 6 s** (sin refresco)
- **Magnético prerruptura**: **+100%** con 1 acumulación, `+25%`/acumulación hasta **+325%** (`4.25×`) con 10 acumulaciones contra Escudos y Sobreguardia
- **Base de ruptura Magnética**: `Q = ReservaMáx × 0.5% × N`, normalizado por `÷ (1 + max(W, 0) × V) × A` (**menor `W` = mayor daño**)
- **Escalado de Daño de estado**: **Cuadrático `S²`** en el DoT forzado de Electricidad por ruptura Magnética (se aplica en la Fase 1 y de nuevo en la Fase 2)
- **Ancla de cabeza `L`**: La última acumulación de Electricidad / Gas fija **`L = 1 + DañoCabeza%`** y el crédito de baja por disparo a la cabeza para **toda la bolsa**


> [!TLDR] Resumen rápido — 5 reglas que cambian cómo armas Magnético y Electricidad
> * **Romper Escudos/Sobreguardia con Magnético genera Electricidad**: Al romper con `N` acumulaciones de Magnético se dispara un paquete único de daño de Electricidad *además* de forzar 1 efecto ordinario de Electricidad dentro de la bolsa compartida del objetivo — usando **solo los mods del arma que rompe** (`+Electricidad%`, Daño de estado, Facción, Duración de estado; `+Magnético%` no hace nada).
> * **Un bono innato de punto débil `W` menor inflige MÁS daño de ruptura Magnética**: Como `W` está en el denominador (`2 ÷ (1 + W)` en humanoides), las armas con `W = 0` (**todas las cuerpo a cuerpo**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Amprex](https://wfsim.app/weapons/Amprex)**) infligen **exactamente 2×** el daño de ruptura Magnética de las armas con `W = 1.0` (**[Lanka](https://wfsim.app/weapons/Lanka)**, **[Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)**). Los mods de disparo a la cabeza nunca cambian `W`.
> * **`+Daño de estado` se aplica dos veces (`S²`) en los DoT de ruptura Magnética**: La Fase 1 multiplica por `S`, y el efecto forzado de Electricidad de la Fase 2 vuelve a multiplicar por `S` una segunda vez — **`+90%` Daño de estado (`S = 1.9`) multiplica los pulsos DoT de ruptura por `3.61×`**.
> * **El ÚLTIMO impacto de Electricidad (o Gas) ancla el bono a la cabeza `L` de toda la bolsa**: Las semillas previas a la cabeza quedan intactas, pero un solo efecto al cuerpo baja el segundo multiplicador de toda la bolsa a `L = 1.0` y desactiva el crédito de baja a la cabeza — mientras que acertar un efecto de Electricidad a la cabeza *después* de una ruptura Magnética eleva la enorme semilla de ruptura a **`L = 1 + DañoCabeza%`**.
> * **Electricidad NO se refresca como Calor**: Todas las acumulaciones se fusionan en un único número por pulso, pero cada acumulación caduca en su propio temporizador de 6 s y su aturdimiento de ~3 s no puede refrescarse mientras esté activo.

## Fórmulas clave

| Mecánica | Fórmula / Constante | Alcance y excepciones |
| --- | --- | --- |
| **Semilla de acumulación de Electricidad** | `Semilla_i = 0.5 × BaseMod × Crít × ParteImpacto_i × Facción × (1 + ModElec) × S` | Capturada por efecto; 6 pulsos en 6 s (`t = 0..5 s`, área de 3 m) |
| **Pulso de Electricidad / Gas** | `Pulso(t) = (∑ Semilla_i) × Facción × L_última × Mitigación(t)` | `L_última` usa la parte impactada de la acumulación **más reciente** (`1 + DañoCabeza%` vs `1.0`) |
| **Magnético prerruptura** | `+100%` (1 acumulación) + `25%`/acumulación extra → **`+325%` con 10 acumulaciones** | Multiplicativo solo contra Escudos y Sobreguardia (nunca Salud); bloquea regeneración |
| **Ruptura Magnética Fase 1** | `Q = ReservaMáx × 0.5% × N` · `Paquete1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`; humanoides `(V=1, A=2)` → neto **`2 ÷ (1 + W)`** |
| **Ruptura Magnética Fase 2** | 1 acumulación forzada de Electricidad (al cuerpo, fija `L_última = 1.0`): `Pulso = 0.5 × Paquete1 × S × (1 + ModElec) × F` | **Doble aplicación `S²`** en `+Daño de estado`; ignora `+Magnético%` |

---

## 1. Por qué Magnético y Electricidad comparten la misma tubería

**Electricidad** es un elemento primario y **Magnético** (Frío + Electricidad) es un elemento combinado, pero a nivel de motor están estrechamente acoplados:

1. **Romper Escudos o Sobreguardia bajo Magnético genera Electricidad directamente**: un paquete inmediato de daño puro de Electricidad **más** una acumulación forzada de estado ordinario de Electricidad.
2. **Ambos entran en exactamente la misma bolsa consolidada de Electricidad**: el efecto forzado de ruptura comparte el reloj y el acumulador de la bolsa — y restablece temporalmente el ancla de zona corporal `L` de toda la bolsa al cuerpo (`1.0`).
3. **Electricidad y Gas comparten la «segunda capa de aterrizaje de disparo a la cabeza»**: son los únicos dos estados DoT cuyos pulsos aterrizan sobre una parte física del cuerpo, por lo que dominar las reglas del ancla de última acumulación de Electricidad explica Gas al mismo tiempo.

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

## 2. Estado de Electricidad (Cadena Tesla)

### Propiedades base y el tercer modelo de DoT

Los estados DoT de Warframe usan **tres** modelos de motor distintos — Electricidad (y Gas) utilizan el Modelo 3:

| Modelo de motor | Estados | Visualización de pulsos | Temporizadores de duración |
| --- | --- | --- | --- |
| **1 · Independiente** | Cortante, Toxina | Número separado por acumulación | Temporizador independiente de 6 s por acumulación |
| **2 · Fusionado + Refresco** | Calor | 1 pulso fusionado/s | Cada acumulación nueva **refresca todas las anteriores** |
| **3 · Fusionado, sin refresco** | **Electricidad, Gas** | 1 pulso fusionado/s | **Temporizadores independientes de 6 s — las anteriores nunca se refrescan** |

Cinco parámetros rígidos de Electricidad:
* **Retardo de 0 segundos (Pulso 1 instantáneo)**: Pulsa en `t = 0, 1, 2, 3, 4, 5 s` (**6 pulsos** durante los 6 s base; incluso con Duración de estado muy negativa sigue disparando el pulso `t = 0`).
* **Acumulaciones ilimitadas** con un radio de arco fijo de **3 m** alrededor del huésped.
* **Aturdimiento de ~3 s no refrescable**: Solo se aturde al huésped afectado (los vecinos a 3 m solo reciben daño). La duración del aturdimiento ignora la Duración de estado y **no puede refrescarse mientras está activo**.

### Fórmula exacta de daño de Electricidad

```text
Semilla de acumulación S(i) = Base modificada × Crítico × ParteImpacto × Facción × Daño de estado S
Daño base por pulso         = 0.5 × (Σ S(i)) × (1 + Mod Electricidad%) × Facción
Daño final por pulso        = Daño base por pulso × Multiplicador de aterrizaje L × Armadura / Resistencias / Viral actuales
```

| Término | Significado |
| --- | --- |
| `Base modificada` | Daño base × mods de daño base únicamente (sin mods elementales; los rayos también multiplican por multidisparo fusionado `M` y rampa actual) |
| `ParteImpacto` | `1.0` cuerpo · `3 × (1 + DañoCabeza%)` en cabezas estándar (los críticos a la cabeza duplican el daño crítico: `1 + k × (2×DC - 1)`) |
| `Facción` | Entra **dos veces (`F²`)** — una vez en `S(i)` y otra vez en el pulso de la bolsa |
| `L` | `1 + DañoCabeza%` cuando la bolsa está anclada a la cabeza · `1.0` cuando está anclada al cuerpo |

### Segunda capa de aterrizaje a la cabeza `L` y ancla de última acumulación

Los pulsos de Toxina, Calor, Cortante y Explosión no aterrizan en ninguna parte del cuerpo — las bonificaciones por disparo a la cabeza se aplican una sola vez dentro de la semilla inicial. **Solo los pulsos de Electricidad y Gas aterrizan sobre una parte corporal**, multiplicando *toda la bolsa consolidada* una segunda vez por **`L = 1 + DañoCabeza%`** cuando está anclada a la cabeza (arcanos **Cortacabezas Primaria** / **Precisión Secundaria**, evoluciones Incarnon de disparo a la cabeza; excluye mods de punto débil como **Agudeza primaria** / **Agudeza de pistola**).

* **Ejemplo (`+80%` daño por disparo a la cabeza)**: impacto estándar a la cabeza = `3 × 1.8 = 5.4×`. Los disparos a la cabeza de Toxina/Calor se quedan en **`5.4×`**, mientras que los de Electricidad y Gas alcanzan `5.4 × 1.8 =` **`9.72×`**.
* **Regla del ancla de última acumulación**:
  1. **Las semillas antiguas nunca se reducen**: las semillas previas de disparo a la cabeza o crítico a la cabeza conservan su captura completa.
  2. **La acumulación aplicada más recientemente fija `L` y el crédito de baja a la cabeza para toda la bolsa**: 10 efectos a la cabeza seguidos de 1 efecto al cuerpo desploman al instante toda la bolsa a `L = 1.0` (sin crédito de baja a la cabeza); 10 efectos al cuerpo seguidos de 1 efecto a la cabeza elevan las 11 acumulaciones a `L = 1 + DañoCabeza%` (y cuentan los pulsos letales como bajas por disparo a la cabeza).
* **Arcos a vecinos de 3 m**: Los vecinos reciben la semilla consolidada completa del huésped (incluido daño sembrado en cabeza) sin obtener icono de estado. Que un vecino también reciba `L` depende de la geometría 3D entre la parte del último efecto del huésped y la parte más cercana del vecino (~**5%** en poses de grupos anclados a la cabeza; **0%** / `L = 1.0` en arcos anclados al cuerpo o de ruptura Magnética en terreno plano). Los arcos de Electricidad se detienen de inmediato al morir el huésped.

> [!BUILD]
> En armas de Electricidad o Gas centradas en disparos a la cabeza (como **[Laetum](https://wfsim.app/weapons/Laetum)** con **Precisión Secundaria**), asegúrate de que tu último efecto dé en la cabeza: exactamente el mismo conteo de impactos (`2` a la cabeza + `1` al cuerpo) varía en un **`1.8×`** completo dependiendo únicamente de si el último efecto cayó en la cabeza o en el cuerpo.

#### Ejemplo resuelto: El orden cabeza/cuerpo cambia los pulsos de Electricidad en 1.8×

**Configuración**: Forma base de **[Laetum](https://wfsim.app/weapons/Laetum)** (`160` base modificada, `2.2×` DC base), `+80%` disparo a la cabeza (`P = 5.4`, `L = 1.8`), `+200%` Electricidad (`×3`), objetivo sin armadura.
Semilla por acumulación (`× 0.5`): cuerpo sin crítico **`80`** · cabeza sin crítico **`432`** · crítico amarillo a la cabeza **`1,900.8`**.

| Secuencia de efectos | Fórmula de bolsa | Pulso mostrado | ¿Baja a la cabeza? |
| --- | --- | :---: | :---: |
| **Cabeza → Cabeza → Cuerpo** (sin crít.) | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **No** (último = cuerpo) |
| **Cuerpo → Cabeza → Cabeza** (sin crít.) | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **Sí** (último = cabeza) |
| **Cabeza (crít.) → Cabeza → Cuerpo** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **No** (conserva semilla crít., pierde `1.8×`) |
| **Cuerpo → Cuerpo → Cabeza (crít.)** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **Sí** (toda la bolsa recibe `1.8×`) |

Gas sigue exactamente la misma matemática.


---

## 3. Gas vs. Electricidad

Gas (Calor + Toxina) comparte con Electricidad el **primer pulso instantáneo a los 0 s**, el modelo de **pulso fusionado / temporizadores independientes de 6 s**, el **ancla `L` de última acumulación** y el **crédito de baja del arma**, con 4 diferencias clave:

| Dimensión | Electricidad | Gas |
| --- | --- | --- |
| **Escalado con mods elementales** | **Sí** — `(1 + Electricidad%)` | **No** — ignora los mods de Calor y Toxina |
| **Límite de acumulaciones y radio** | **Ilimitado** · fijo **3 m** | **10 acumulaciones** · **3 m** + `0.3 m`/acumulación (máx. **6 m**) |
| **Tras morir el huésped** | Los arcos desaparecen al instante | **La nube permanece anclada y termina de pulsar** |
| **Control de masas** | Aturdimiento de ~3 s al huésped (sin refresco) | Ninguno |

---

## 4. Estado Magnético y efectos de ruptura en dos fases

Magnético se resuelve en dos fases distintas: la **amplificación prerruptura** y el **estallido de ruptura en dos etapas**.


### Fase 1: Prerruptura (Acumulaciones de disrupción Magnética)
* **Duración y límite**: **6 s** por acumulación, con tope de **10 acumulaciones** (reemplazo FIFO entre todas las fuentes).
* **Multiplicador a Escudos y Sobreguardia**: **+100%** (`2.00×`) con 1 acumulación, **+25%** por cada acumulación adicional, hasta **+325% (`4.25×`) con 10 acumulaciones**; además detiene la regeneración natural de escudos. Se aplica estrictamente a Escudos y Sobreguardia — nunca a la Salud.

### Fase 2: El momento de la ruptura (Fórmula de 4 pasos)

En el instante en que se rompen los Escudos o la Sobreguardia mientras el objetivo tiene `N` acumulaciones de Magnético (`1 ≤ N ≤ 10`), el motor **captura `N`** y atribuye **todos los modificadores (`W`, `+Electricidad%`, Daño de estado, Duración de estado, Facción) al arma que rompe** — incluso si otra arma preparadora aplicó las 10 acumulaciones de Magnético:

```text
Paso 1 · Fuente bruta:           Q = Escudo o Sobreguardia máx. × 0.5% × N
Paso 2 · Norm. de punto débil:   Norm = Q ÷ (1 + max(W, 0) × V)
                                 Semilla base ruptura = Norm × S (1.ª) × Factor objetivo A × Mejora final
Paso 3 · Paquete Fase 1:         Paquete1 = Semilla base ruptura × Facción × Armadura / Resistencias
Paso 4 · Efecto Elec. Fase 2:    Semilla forzada = Semilla base ruptura × S (2.ª → S²) × Facción
```

* **Etapa 1 (Paquete único de ruptura)**: Impacto fijo al cuerpo, no puede ser crítico, ignora bonos de disparo a la cabeza y `+Magnético%`, sigue infligiendo daño aunque el objetivo sea inmune a *efectos de estado* de Electricidad, y **encadena en cascada** una segunda ruptura Magnética si un paquete de ruptura de Sobreguardia quiebra además los Escudos subyacentes.
* **Etapa 2 (Efecto forzado de Electricidad — doble aplicación `S²`)**: Empuja 1 acumulación ordinaria de Electricidad a la bolsa compartida (primer pulso a `0 s`, `6 s`, arco de `3 m`). Como `S` se aplica en el Paso 2 y de nuevo en el Paso 4, **el Daño de estado escala el DoT de forma cuadrática (`S²`)** — `+90%` Daño de estado (`S = 1.9`) multiplica los pulsos DoT de ruptura por **`3.61×`**. Usa el **`+Electricidad%`**, Duración de estado y Facción (`F²`) del arma que rompe, ignorando `+Magnético%`.

### Los 5 niveles de bono innato de punto débil (`W`)

**`W`** es una propiedad innata oculta integrada en el perfil base de cada arma (heredada por formas Incarnon y disparos secundarios; **completamente inalterable por mods de disparo a la cabeza, Cortacabezas Primaria / Precisión Secundaria o evoluciones**). Como `W` aparece en el denominador `1 + max(W, 0) × V`, **un `W` menor produce mayor daño de ruptura Magnética**:

```text
Magnetic Break Humanoid Multiplier  2 / (1 + W)   (lower W = higher break damage)
  W = 0.0  [####################]  2.00x Q  (10.0% pool @ 10 stacks) — All Melee, Kuva Nukor, Amprex
  W = 0.2  [################    ]  1.67x Q  ( 8.3% pool @ 10 stacks) — Torid, Phantasma, Tenet Cycron
  W = 0.4  [##############      ]  1.43x Q  ( 7.1% pool @ 10 stacks) — Vectis / Vulkar / Snipetron
  W = 0.5  [#############       ]  1.33x Q  ( 6.7% pool @ 10 stacks) — Laetum, Burston, Phenmor
  W = 1.0  [##########          ]  1.00x Q  ( 5.0% pool @ 10 stacks) — Lanka, Rubico, Nataruk, Akarius
```

| `W` nativo | Mult. humanoide `2÷(1+W)` | % reserva a 10 acum. | Patrón de clase y armas representativas |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **Todas las cuerpo a cuerpo** (**[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)**, **[Xoris](https://wfsim.app/weapons/Xoris)**, **[Harmony](https://wfsim.app/weapons/Harmony)**, **[Hate](https://wfsim.app/weapons/Hate)**, **[Okina Prime](https://wfsim.app/weapons/Okina_Prime)**), mayoría de Archcañones (**[Grattler](https://wfsim.app/weapons/Grattler)**, **[Imperator Vándalo](https://wfsim.app/weapons/Imperator_Vandal)**, **[Ayanga Kuva](https://wfsim.app/weapons/Kuva_Ayanga)**, **[Corvas Prime](https://wfsim.app/weapons/Corvas_Prime)**), rayos/lanzadores sin punto débil (**[Amprex](https://wfsim.app/weapons/Amprex)**, **[Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith)**, **[Plasmor Arca Tenet](https://wfsim.app/weapons/Tenet_Arca_Plasmor)**, **[Ogris Kuva](https://wfsim.app/weapons/Kuva_Ogris)**, **[Tonkor Kuva](https://wfsim.app/weapons/Kuva_Tonkor)**, **[Envoy Tenet](https://wfsim.app/weapons/Tenet_Envoy)**, **[Stahlta](https://wfsim.app/weapons/Stahlta)**, **[Scourge Prime](https://wfsim.app/weapons/Scourge_Prime)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Atomos](https://wfsim.app/weapons/Atomos)**, **[Gammacor](https://wfsim.app/weapons/Gammacor)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**, **[Spectra Vándalo](https://wfsim.app/weapons/Spectra_Vandal)**, **[Pox Coda](https://wfsim.app/weapons/Coda_Pox)**, **[Angstrum Prisma](https://wfsim.app/weapons/Prisma_Angstrum)**) |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | Rifles automáticos, escopetas, pistolas automáticas, armas de centinela (**[Torid](https://wfsim.app/weapons/Torid)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)**, **[Strun Prime](https://wfsim.app/weapons/Strun_Prime)**, **[Felarx](https://wfsim.app/weapons/Felarx)**, **[Cedo Prime](https://wfsim.app/weapons/Cedo_Prime)**, **[Sobek Kuva](https://wfsim.app/weapons/Kuva_Sobek)**, **[Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma)**, **[Zarr Kuva](https://wfsim.app/weapons/Kuva_Zarr)**, **[Chakkhurr Kuva](https://wfsim.app/weapons/Kuva_Chakkhurr)**, **[Braton Prime](https://wfsim.app/weapons/Braton_Prime)**, **[Boltor Prime](https://wfsim.app/weapons/Boltor_Prime)**, **[Soma Prime](https://wfsim.app/weapons/Soma_Prime)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Ocucor](https://wfsim.app/weapons/Ocucor)**, **[Furis](https://wfsim.app/weapons/Furis)**, **[Toxocyst Dobles](https://wfsim.app/weapons/Dual_Toxocyst)**, **[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)**, **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**, **[Helstrum](https://wfsim.app/weapons/Helstrum)**) |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **Exactamente 6 francotiradores clásicos**: **[Vectis](https://wfsim.app/weapons/Vectis) / [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime)**, **[Vulkar](https://wfsim.app/weapons/Vulkar) / [Vulkar Fantasma](https://wfsim.app/weapons/Vulkar_Wraith)**, **[Snipetron](https://wfsim.app/weapons/Snipetron) / [Snipetron Vándalo](https://wfsim.app/weapons/Snipetron_Vandal)** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | Rifles semiautomáticos/ráfaga, pistolas de precisión, cuchillos arrojadizos (**[Phenmor](https://wfsim.app/weapons/Phenmor)**, **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)**, **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)**, **[Sybaris Prime](https://wfsim.app/weapons/Sybaris_Prime)**, **[Tiberon Prime](https://wfsim.app/weapons/Tiberon_Prime)**, **[Lenz](https://wfsim.app/weapons/Lenz)**, **[Ferrox](https://wfsim.app/weapons/Ferrox)**, **[Laetum](https://wfsim.app/weapons/Laetum)**, **[Lex Prime](https://wfsim.app/weapons/Lex_Prime)**, **[Sicarus Prime](https://wfsim.app/weapons/Sicarus_Prime)**, **[Knell Prime](https://wfsim.app/weapons/Knell_Prime)**, **[Plinx Tenet](https://wfsim.app/weapons/Tenet_Plinx)**, **[Catabolyst Coda](https://wfsim.app/weapons/Coda_Catabolyst)**, **[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)**, **[Grimorio](https://wfsim.app/weapons/Grimoire)**, **[Marelok](https://wfsim.app/weapons/Marelok)**, **[Mausolon](https://wfsim.app/weapons/Mausolon)**, **[Cyngas](https://wfsim.app/weapons/Cyngas)**) |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | Arcos, francotiradores/cañones de riel de alto nivel y excepciones explosivas (**[Lanka](https://wfsim.app/weapons/Lanka)**, **[Rubico](https://wfsim.app/weapons/Rubico) / [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)**, **[Perigale Prime](https://wfsim.app/weapons/Perigale_Prime)**, **[Opticor Vándalo](https://wfsim.app/weapons/Opticor_Vandal)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)**, **[Dread](https://wfsim.app/weapons/Dread)**, **[Paris Prime](https://wfsim.app/weapons/Paris_Prime)**, **[Cernos Prime](https://wfsim.app/weapons/Cernos_Prime)**, **[Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime)**, **[Cinta](https://wfsim.app/weapons/Cinta)**, **[Miter](https://wfsim.app/weapons/Miter)**, **[Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime)**, **[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)**) |

**Factores de punto débil por objetivo `(V, A)`**:
* **Humanoides estándar** (Artillero pesado, Tripulante, Thrax, Legacito): `V = 1.0, A = 2.0` → diferencia completa de `2×` entre `W = 0.0` y `W = 1.0`.
* **Demolisher Devourer**: `V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)` (los 5 niveles quedan dentro de un 5% de `2.00 × Q`).
* **Techrot Babau y Acólitos**: Omiten la normalización → **`1.00 × Q`** plano sin importar `W`.

### Interacción con bolsas de Electricidad a la cabeza

Como el efecto forzado de Electricidad de la Etapa 2 entra en la bolsa compartida como **impacto al cuerpo**:
1. Romper baja temporalmente a `L = 1.0` cualquier bolsa de Electricidad previamente anclada a la cabeza (las semillas anteriores a la cabeza permanecen intactas).
2. Acierta **1 efecto ordinario de Electricidad a la cabeza tras la ruptura** para devolver toda la bolsa a `L = 1 + DañoCabeza%` — **amplificando incluso la enorme semilla de ruptura Magnética derivada de Escudos/Sobreguardia con tu bonificación de disparo a la cabeza**.

> [!BUILD]
> Para maximizar el daño de ruptura Magnética contra Sobreguardia Eximus en Camino de Acero: rompe con un arma de **`W = 0.0` o `W = 0.2`** equipada con **`+Daño de estado` (`S²`)** y **`+Electricidad%`** (nunca apiles `+Magnético%` esperando rupturas mayores), y luego conecta un efecto de Electricidad a la cabeza si llevas **Cortacabezas Primaria** o **Precisión Secundaria**.

---

## 5. Ejemplos de cálculo resueltos

#### Ruptura de Sobreguardia paso a paso: Laetum (W=0.5) desde base hasta S² + Facción + ancla a la cabeza

**Objetivo**: Artillero pesado corrupto Eximus Nv. 50 en Camino de Acero (sin armadura, Sobreguardia máx. **`103,623`**, `V=1, A=2`) con **10 acumulaciones de Magnético**.
**Arma que rompe**: **[Laetum](https://wfsim.app/weapons/Laetum)** (`W = 0.5`, `+80%` disparo a la cabeza, `+200%` Magnético).

1. **Fuente bruta**: `Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **Normalización de punto débil**: `5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **Progresión capa por capa**:
   * **Sin mods relevantes** (sin Elec., sin S, sin Facción): Fase 1 **`6,908`** · Pulso Fase 2 **`3,454`** (6 pulsos = `20,724`; `+200%` Magnético y `+80%` disparo a la cabeza tienen 0 efecto aquí).
   * **`+165%` Electricidad**: Fase 1 sigue en **`6,908`** · Pulso Fase 2 `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**.
   * **Añadir `+90%` Daño de estado (`S = 1.9`)**: Fase 1 **`13,126`** (`1× S`) · Pulso Fase 2 **`33,044`** (`1.9² = 3.61×` sobre `9,153`).
   * **Añadir `+55%` Facción (`F = 1.55`)**: Fase 1 **`20,345`** · Pulso Fase 2 **`79,387`** (`F²`).
   * **Con `900` de Armadura** (`51.96%` RD, `× 0.4804`): Fase 1 **`9,774`** · Pulso Fase 2 **`38,138`**.
   * **Sin armadura + 1 efecto de Electricidad a la cabeza tras romper (`L = 1.8`)**: Solo la semilla de ruptura salta a **`142,897`/pulso**.


#### Los 5 niveles de W rompiendo el mismo Escudo de Tripulante Nv. 100 Camino de Acero (Escudo máx. 19,157 · 10 acum. · Q = 957.85)

| Nivel del arma que rompe | Norm `Q÷(1+W)` | Fase 1 base | Pulso Elec. base | `+165% Elec +90% S`: Fase 1 | `+165% Elec +90% S`: Pulso (`S²`) | Relación vs. `W=1.0` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**: **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** / **[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**: **[Torid](https://wfsim.app/weapons/Torid)** / **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**: **[Vectis Prime](https://wfsim.app/weapons/Vectis_Prime)** / **[Vulkar Fantasma](https://wfsim.app/weapons/Vulkar_Wraith)** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**: **[Laetum](https://wfsim.app/weapons/Laetum)** / **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**: **[Lanka](https://wfsim.app/weapons/Lanka)** / **[Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)** / **[Nataruk](https://wfsim.app/weapons/Nataruk)** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

Comprobaciones por nivel y a 1 acumulación: **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** (`W = 0`, 10 acumulaciones) pulsa `806` en Nv. 80 (`16,128` escudo), `661` con `-18%` de **Rotura de escudos** (`13,225`), `958` en Nv. 100 (`19,157`) y `1,097` en Nv. 120 (`21,948`). Con 1 acumulación sobre un Tripulante de `14,789` de escudo (`Q = 73.95`), **[Gammacor](https://wfsim.app/weapons/Gammacor)** (`W = 0`) pulsa **`74`** frente a **[Lanka](https://wfsim.app/weapons/Lanka)** (`W = 1.0`) **`37`** (y `92` frente a `46` en un Tripulante de élite con `18,486` de escudo).


#### Comparativa de clases de objetivo (Humanoide vs. Demolisher Devourer vs. Babau/Acólito · Reserva 100k · 900 Armadura)

**Configuración**: `100,000` Escudo/Sobreguardia, 10 acumulaciones de Magnético (`Q = 5,000`), `+165%` Elec., `+90%` Daño de estado (`S = 1.9`), `+55%` Facción (`1.55`), `+80%` Disparo a la cabeza (`L = 1.8`), `900` Armadura (`× 0.4804`).

| Clase de objetivo `(V, A)` | `W` del arma | Norm | Fase 1 (Posarmadura) | Pulso cuerpo Fase 2 | Ancla cabeza posruptura (`L=1.8`) |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Humanoide estándar** (`V=1.0, A=2.0`) | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| Igual | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| Igual | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **Demolisher Devourer** (`V=0.05, A=2.0`) | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **Techrot Babau / Acólitos** (`1.0 × Q`) | Cualquier `W` | 5,000 *(×1)* | **7,074** | **27,603** | **49,686** |


---

## 6. Comparativa de referencia rápida

| Dimensión | Magnético (Disrupción + Ruptura) | Electricidad (Cadena Tesla) | Gas (Nube de Gas) |
| --- | --- | --- | --- |
| **Elementos** | Frío + Electricidad | Primario (Electricidad) | Calor + Toxina |
| **Primer pulso y duración** | Paquete instantáneo + Elec. forzada a `0 s` (`6 s`) | **`0 s`** (`0..5 s`, 6 pulsos) | **`0 s`** (`0..5 s`, 6 pulsos) |
| **Límite de acumulaciones** | `10` acumulaciones (FIFO) | **Ilimitado** | **`10` acumulaciones** |
| **Modelo de temporizador** | Captura `N` al romper; entra a la bolsa de Elec. | Pulso fusionado, temporizadores independientes (sin refresco) | Pulso fusionado, temporizadores independientes (sin refresco) |
| **Escalado con mods elementales** | Ignora Magnético%; **usa el Electricidad% del arma que rompe** | **Sí** `(1 + Electricidad%)` | **No** (ignora Calor y Toxina) |
| **Daño de estado** | Paquete `1×`, Elec. forzada **doble aplicación `S²`** | `1×` (`S`) | `1×` (`S`) |
| **Punto débil innato `W`** | **Inverso**: `2÷(1+W)` en humanoides | Ninguno | Ninguno |
| **2.ª capa de aterrizaje `L`** | Entra al cuerpo; anclada por la última acumulación de Elec. | **Sí** (la última acumulación fija toda la bolsa) | **Sí** (la última acumulación fija toda la bolsa) |
| **Área y muerte** | Hereda arco de 3 m; desaparece al morir | Fijo **3 m**; desaparece al morir el huésped | **3 m → 6 m**; **persiste tras morir el huésped** |
| **CC / Utilidad** | `+100%–+325%` vs. Escudo/SG, frena regeneración | Aturdimiento de ~3 s al huésped (**sin refresco**) | Ninguno |

---

## 7. Mitos comunes vs. Realidad

> [!MYTH]
> **Myth**: La ruptura Magnética siempre inflige un 3%/acumulación del Escudo o Sobreguardia máximos, de forma idéntica en todas las armas.
> **Reality**: El coeficiente base es **0.5%/acumulación**, dividido por `1 + max(W, 0) × V` y multiplicado por el factor del objetivo `A`. En humanoides (`2 ÷ (1 + W)`), **las armas con `W = 0` (todas las cuerpo a cuerpo, [Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)) infligen el doble** de daño de ruptura que **las armas con `W = 1.0` ([Lanka](https://wfsim.app/weapons/Lanka), [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime))**.

> [!MYTH]
> **Myth**: Equipar Cortacabezas Primaria / Precisión Secundaria o mods de disparo a la cabeza aumenta `W` y perjudica el daño de ruptura Magnética.
> **Reality**: `W` es una estadística innata fija del arma que ningún mod, arcano o evolución puede alterar. El daño por disparo a la cabeza nunca reduce las rupturas Magnéticas — y de hecho las potencia en cuanto un efecto de Electricidad a la cabeza tras la ruptura ancla la bolsa a `L`.

> [!MYTH]
> **Myth**: La ruptura Magnética usa los mods del arma preparadora de Magnético y escala con `+Magnético%`.
> **Reality**: Todas las estadísticas provienen del **arma que rompe el Escudo o la Sobreguardia**. La Fase 2 ignora `+Magnético%` y escala con **`+Electricidad%`**, Duración de estado, Facción y Daño de estado del arma que rompe.

> [!MYTH]
> **Myth**: El Daño de estado solo se aplica una vez a los efectos de Electricidad por ruptura Magnética.
> **Reality**: La Fase 1 multiplica por `S`, y el efecto forzado de Electricidad de la Fase 2 vuelve a multiplicar por `S` una segunda vez — dando un **escalado cuadrático `S²`** (`+90%` Daño de estado = `3.61×` daño por pulso).

> [!MYTH]
> **Myth**: Electricidad refresca su duración y aturdimiento de forma indefinida igual que Calor.
> **Reality**: Electricidad se fusiona en un solo número mostrado, pero **cada acumulación caduca con su propio temporizador de 6 s**, y su aturdimiento de ~3 s **no puede refrescarse mientras está activo**.

> [!MYTH]
> **Myth**: Impactar en el cuerpo tras disparar a la cabeza no afecta a las acumulaciones previas de Electricidad o Gas a la cabeza.
> **Reality**: Las semillas previas a la cabeza permanecen intactas, pero **la parte del cuerpo del último efecto determina de inmediato el multiplicador de aterrizaje `L` y el crédito de baja a la cabeza de toda la bolsa** (`Cabeza → Cabeza → Cuerpo` frente a `Cuerpo → Cabeza → Cabeza` difiere en `1 + DañoCabeza%`).

## Appendix: Complete Weapon Native Weakpoint (W) Index

### W = 0.0 (Humanoid net 2.00× · 87 non-melee + all 229 melee)

[Adarza Claws](https://wfsim.app/weapons/Adarza_Claws), [Aegrit](https://wfsim.app/weapons/Aegrit), [Afentis](https://wfsim.app/weapons/Afentis), [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime), [Amprex](https://wfsim.app/weapons/Amprex), [Angstrum](https://wfsim.app/weapons/Angstrum), [Angstrum Prisma](https://wfsim.app/weapons/Prisma_Angstrum), [Arco de Artemisa](https://wfsim.app/weapons/Artemis_Bow), [Atomos](https://wfsim.app/weapons/Atomos), [Bastón de Hierro](https://wfsim.app/weapons/Iron_Staff), [Cantare](https://wfsim.app/weapons/Cantare), [Cargador Balefire](https://wfsim.app/weapons/Balefire_Charger), [Castanas](https://wfsim.app/weapons/Castanas), [Castanas Sancti](https://wfsim.app/weapons/Sancti_Castanas), [Chesa Claws](https://wfsim.app/weapons/Chesa_Claws), [Clones de sombra](https://wfsim.app/weapons/Shadow_Clones), [Crescent Claws](https://wfsim.app/weapons/Crescent_Claws), [Desarmador](https://wfsim.app/weapons/Deconstructor), [Desarmador Prime](https://wfsim.app/weapons/Deconstructor_Prime), [Dex Pixia](https://wfsim.app/weapons/Dex_Pixia), [Diwata](https://wfsim.app/weapons/Diwata), [Embolist](https://wfsim.app/weapons/Embolist), [Envoy Tenet](https://wfsim.app/weapons/Tenet_Envoy), [Espada exaltada](https://wfsim.app/weapons/Exalted_Blade), [Exergis](https://wfsim.app/weapons/Exergis), [Gammacor](https://wfsim.app/weapons/Gammacor), [Gammacor Synoid](https://wfsim.app/weapons/Synoid_Gammacor), [Garras de Garuda](https://wfsim.app/weapons/Garuda_Talons), [Garras de Garuda Prime](https://wfsim.app/weapons/Garuda_Prime_Talons), [Garras de sombra](https://wfsim.app/weapons/Shadow_Claws), [Garras de Valkyr](https://wfsim.app/weapons/Valkyr_Talons), [Gloria](https://wfsim.app/weapons/Glory), [Helminth Claws](https://wfsim.app/weapons/Helminth_Claws), [Huras Claws](https://wfsim.app/weapons/Huras_Claws), [Ignis](https://wfsim.app/weapons/Ignis), [Ignis Fantasma](https://wfsim.app/weapons/Ignis_Wraith), [Javlok](https://wfsim.app/weapons/Javlok), [Kompressa](https://wfsim.app/weapons/Kompressa), [Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime), [Kulstar](https://wfsim.app/weapons/Kulstar), [Latigazo quebrantado](https://wfsim.app/weapons/Shattered_Lash), [Lizzie](https://wfsim.app/weapons/Lizzie), [Látigo garra](https://wfsim.app/weapons/Whipclaw), [Medjay Claws](https://wfsim.app/weapons/Medjay_Claws), [Noctua](https://wfsim.app/weapons/Noctua), [Nukor](https://wfsim.app/weapons/Nukor), [Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor), [Ogris](https://wfsim.app/weapons/Ogris), [Ogris Kuva](https://wfsim.app/weapons/Kuva_Ogris), [Panzer Claws](https://wfsim.app/weapons/Panzer_Claws), [Penta](https://wfsim.app/weapons/Penta), [Penta Carmín](https://wfsim.app/weapons/Carmine_Penta), [Penta Secura](https://wfsim.app/weapons/Secura_Penta), [Pharaoh Claws](https://wfsim.app/weapons/Pharaoh_Claws), [Plasmor Arca](https://wfsim.app/weapons/Arca_Plasmor), [Plasmor Arca Tenet](https://wfsim.app/weapons/Tenet_Arca_Plasmor), [Pox](https://wfsim.app/weapons/Pox), [Pox Coda](https://wfsim.app/weapons/Coda_Pox), [Purgator 1](https://wfsim.app/weapons/Purgator_1), [Puños de Desprendimiento](https://wfsim.app/weapons/Landslide_Fists), [Raksa Claws](https://wfsim.app/weapons/Raksa_Claws), [Reguladoras](https://wfsim.app/weapons/Regulators), [Rompenúcleos](https://wfsim.app/weapons/Corecracker), [Sahasa Claws](https://wfsim.app/weapons/Sahasa_Claws), [Scourge](https://wfsim.app/weapons/Scourge), [Scourge Prime](https://wfsim.app/weapons/Scourge_Prime), [Scyotid](https://wfsim.app/weapons/Scyotid), [Seer](https://wfsim.app/weapons/Seer), [Seer Kuva](https://wfsim.app/weapons/Kuva_Seer), [Simulor](https://wfsim.app/weapons/Simulor), [Simulor Synoid](https://wfsim.app/weapons/Synoid_Simulor), [Sly Claws](https://wfsim.app/weapons/Sly_Claws), [Smeeta Claws](https://wfsim.app/weapons/Smeeta_Claws), [Spectra](https://wfsim.app/weapons/Spectra), [Spectra Vándalo](https://wfsim.app/weapons/Spectra_Vandal), [Stahlta](https://wfsim.app/weapons/Stahlta), [Staticor](https://wfsim.app/weapons/Staticor), [Stug](https://wfsim.app/weapons/Stug), [Sunika Claws](https://wfsim.app/weapons/Sunika_Claws), [Talons](https://wfsim.app/weapons/Talons), [Tonkor](https://wfsim.app/weapons/Tonkor), [Tonkor Kuva](https://wfsim.app/weapons/Kuva_Tonkor), [Vasca Claws](https://wfsim.app/weapons/Vasca_Claws), [Venari Claws](https://wfsim.app/weapons/Venari_Claws), [Venari Prime Claws](https://wfsim.app/weapons/Venari_Prime_Claws), [Viento Desértico](https://wfsim.app/weapons/Desert_Wind), [Vizier Claws](https://wfsim.app/weapons/Vizier_Claws)

### W = 0.2 (Humanoid net 1.67× · 214 non-melee)

[Aeolak](https://wfsim.app/weapons/Aeolak), [Afuris](https://wfsim.app/weapons/Afuris), [Afuris Prime](https://wfsim.app/weapons/Afuris_Prime), [Aguijón](https://wfsim.app/weapons/Stinger), [Akbronco](https://wfsim.app/weapons/Akbronco), [Akbronco Prime](https://wfsim.app/weapons/Akbronco_Prime), [Akjagara](https://wfsim.app/weapons/Akjagara), [Akjagara Prime](https://wfsim.app/weapons/Akjagara_Prime), [Aksomati](https://wfsim.app/weapons/Aksomati), [Aksomati Prime](https://wfsim.app/weapons/Aksomati_Prime), [Akstiletto](https://wfsim.app/weapons/Akstiletto), [Akstiletto Prime](https://wfsim.app/weapons/Akstiletto_Prime), [Akzani](https://wfsim.app/weapons/Akzani), [Alternox](https://wfsim.app/weapons/Alternox), [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime), [Arbucep](https://wfsim.app/weapons/Arbucep), [Argonak](https://wfsim.app/weapons/Argonak), [Artax](https://wfsim.app/weapons/Artax), [Astilla](https://wfsim.app/weapons/Astilla), [Astilla Prime](https://wfsim.app/weapons/Astilla_Prime), [AX-52](https://wfsim.app/weapons/AX-52), [Ayanga Kuva](https://wfsim.app/weapons/Kuva_Ayanga), [Azima](https://wfsim.app/weapons/Azima), [Barredora](https://wfsim.app/weapons/Sweeper), [Barredora Prime](https://wfsim.app/weapons/Sweeper_Prime), [Basmu](https://wfsim.app/weapons/Basmu), [Bassocyst Coda](https://wfsim.app/weapons/Coda_Bassocyst), [Battacor](https://wfsim.app/weapons/Battacor), [Baza](https://wfsim.app/weapons/Baza), [Baza Prime](https://wfsim.app/weapons/Baza_Prime), [Boar](https://wfsim.app/weapons/Boar), [Boar Prime](https://wfsim.app/weapons/Boar_Prime), [Boltor](https://wfsim.app/weapons/Boltor), [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime), [Boltor Telos](https://wfsim.app/weapons/Telos_Boltor), [Brakk](https://wfsim.app/weapons/Brakk), [Brakk Kuva](https://wfsim.app/weapons/Kuva_Brakk), [Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma), [Braton](https://wfsim.app/weapons/Braton), [Braton Prime](https://wfsim.app/weapons/Braton_Prime), [Braton Vándalo](https://wfsim.app/weapons/Braton_Vandal), [Bronco](https://wfsim.app/weapons/Bronco), [Bronco Prime](https://wfsim.app/weapons/Bronco_Prime), [Bubonico](https://wfsim.app/weapons/Bubonico), [Bubonico Coda](https://wfsim.app/weapons/Coda_Bubonico), [Buzlok](https://wfsim.app/weapons/Buzlok), [Cedo](https://wfsim.app/weapons/Cedo), [Cedo Prime](https://wfsim.app/weapons/Cedo_Prime), [Cestra](https://wfsim.app/weapons/Cestra), [Cestras dobles](https://wfsim.app/weapons/Dual_Cestra), [Cestras Dobles Secura](https://wfsim.app/weapons/Secura_Dual_Cestra), [Chakkhurr Kuva](https://wfsim.app/weapons/Kuva_Chakkhurr), [Convectrix](https://wfsim.app/weapons/Convectrix), [Corinth](https://wfsim.app/weapons/Corinth), [Corinth Prime](https://wfsim.app/weapons/Corinth_Prime), [Cortege](https://wfsim.app/weapons/Cortege), [Corvas](https://wfsim.app/weapons/Corvas), [Corvas Prime](https://wfsim.app/weapons/Corvas_Prime), [Cryotra](https://wfsim.app/weapons/Cryotra), [Cyanex](https://wfsim.app/weapons/Cyanex), [Cycron](https://wfsim.app/weapons/Cycron), [Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron), [Decuriones Dobles](https://wfsim.app/weapons/Dual_Decurion), [Decuriones Dobles Prisma](https://wfsim.app/weapons/Prisma_Dual_Decurions), [Dera](https://wfsim.app/weapons/Dera), [Dera Vándalo](https://wfsim.app/weapons/Dera_Vandal), [Detron](https://wfsim.app/weapons/Detron), [Detron Mara](https://wfsim.app/weapons/Mara_Detron), [Detron Tenet](https://wfsim.app/weapons/Tenet_Detron), [Dex Furis](https://wfsim.app/weapons/Dex_Furis), [Diplos Tenet](https://wfsim.app/weapons/Tenet_Diplos), [Drakgoon](https://wfsim.app/weapons/Drakgoon), [Drakgoon Kuva](https://wfsim.app/weapons/Kuva_Drakgoon), [EFV-5 Júpiter](https://wfsim.app/weapons/EFV-5_Jupiter), [Enkaus](https://wfsim.app/weapons/Enkaus), [Epitaph](https://wfsim.app/weapons/Epitaph), [Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime), [Euphona Prime](https://wfsim.app/weapons/Euphona_Prime), [Felarx](https://wfsim.app/weapons/Felarx), [Fluctus](https://wfsim.app/weapons/Fluctus), [Fulmin](https://wfsim.app/weapons/Fulmin), [Fulmin Prime](https://wfsim.app/weapons/Fulmin_Prime), [Furis](https://wfsim.app/weapons/Furis), [Glaxion](https://wfsim.app/weapons/Glaxion), [Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion), [Glaxion Vándalo](https://wfsim.app/weapons/Glaxion_Vandal), [Gorgon](https://wfsim.app/weapons/Gorgon), [Gorgon Fantasma](https://wfsim.app/weapons/Gorgon_Wraith), [Gorgon Prisma](https://wfsim.app/weapons/Prisma_Gorgon), [Gotva Prime](https://wfsim.app/weapons/Gotva_Prime), [Grakata](https://wfsim.app/weapons/Grakata), [Grakata Prisma](https://wfsim.app/weapons/Prisma_Grakata), [Grakatas Gemelas](https://wfsim.app/weapons/Twin_Grakatas), [Grattler](https://wfsim.app/weapons/Grattler), [Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler), [Gremlins gemelas](https://wfsim.app/weapons/Twin_Gremlins), [Gremlins Gemelas Prisma](https://wfsim.app/weapons/Prisma_Twin_Gremlins), [Harpak](https://wfsim.app/weapons/Harpak), [Hek](https://wfsim.app/weapons/Hek), [Hek Kuva](https://wfsim.app/weapons/Kuva_Hek), [Hek Vaykor](https://wfsim.app/weapons/Vaykor_Hek), [Helstrum](https://wfsim.app/weapons/Helstrum), [Hema](https://wfsim.app/weapons/Hema), [Hema Coda](https://wfsim.app/weapons/Coda_Hema), [Higasa](https://wfsim.app/weapons/Higasa), [Hind](https://wfsim.app/weapons/Hind), [Hind Kuva](https://wfsim.app/weapons/Kuva_Hind), [Hystrix](https://wfsim.app/weapons/Hystrix), [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime), [Imperator](https://wfsim.app/weapons/Imperator), [Imperator Vándalo](https://wfsim.app/weapons/Imperator_Vandal), [Karak](https://wfsim.app/weapons/Karak), [Karak Fantasma](https://wfsim.app/weapons/Karak_Wraith), [Karak Kuva](https://wfsim.app/weapons/Kuva_Karak), [Kohm](https://wfsim.app/weapons/Kohm), [Kohm Kuva](https://wfsim.app/weapons/Kuva_Kohm), [Kohmak](https://wfsim.app/weapons/Kohmak), [Kohmak Gemelas](https://wfsim.app/weapons/Twin_Kohmak), [Komorex](https://wfsim.app/weapons/Komorex), [Larkspur](https://wfsim.app/weapons/Larkspur), [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime), [Láser de ráfagas](https://wfsim.app/weapons/Burst_Laser), [Láser de Ráfagas Prime](https://wfsim.app/weapons/Burst_Laser_Prime), [Láser de ráfagas Prisma](https://wfsim.app/weapons/Prisma_Burst_Laser), [Mandonel](https://wfsim.app/weapons/Mandonel), [MK1-Braton](https://wfsim.app/weapons/MK1-Braton), [MK1-Furis](https://wfsim.app/weapons/MK1-Furis), [MK1-Strun](https://wfsim.app/weapons/MK1-Strun), [Morgha](https://wfsim.app/weapons/Morgha), [Multron](https://wfsim.app/weapons/Multron), [Nagantaka](https://wfsim.app/weapons/Nagantaka), [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime), [Ocucor](https://wfsim.app/weapons/Ocucor), [Panthera](https://wfsim.app/weapons/Panthera), [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime), [Paracyst](https://wfsim.app/weapons/Paracyst), [Phaedra](https://wfsim.app/weapons/Phaedra), [Phage](https://wfsim.app/weapons/Phage), [Phantasma](https://wfsim.app/weapons/Phantasma), [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime), [Pyrana](https://wfsim.app/weapons/Pyrana), [Pyrana Prime](https://wfsim.app/weapons/Pyrana_Prime), [Quanta](https://wfsim.app/weapons/Quanta), [Quanta Mutalítica](https://wfsim.app/weapons/Mutalist_Quanta), [Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta), [Quanta Vándalo](https://wfsim.app/weapons/Quanta_Vandal), [Quartakk](https://wfsim.app/weapons/Quartakk), [Quartakk Kuva](https://wfsim.app/weapons/Kuva_Quartakk), [Quatz](https://wfsim.app/weapons/Quatz), [Rauta](https://wfsim.app/weapons/Rauta), [Rauta Prime](https://wfsim.app/weapons/Rauta_Prime), [Reconifex](https://wfsim.app/weapons/Reconifex), [Rifle de Flujo](https://wfsim.app/weapons/Flux_Rifle), [Rifle de flujo Tenet](https://wfsim.app/weapons/Tenet_Flux_Rifle), [Rifle Deth Machine](https://wfsim.app/weapons/Deth_Machine_Rifle), [Rifle Deth Machine Prime](https://wfsim.app/weapons/Deth_Machine_Rifle_Prime), [Rifle láser](https://wfsim.app/weapons/Laser_Rifle), [Rifle láser Prime](https://wfsim.app/weapons/Prime_Laser_Rifle), [Rogga Gemelas](https://wfsim.app/weapons/Twin_Rogga), [Sagek Prime](https://wfsim.app/weapons/Sagek_Prime), [Shedu](https://wfsim.app/weapons/Shedu), [Sobek](https://wfsim.app/weapons/Sobek), [Sobek Kuva](https://wfsim.app/weapons/Kuva_Sobek), [Soma](https://wfsim.app/weapons/Soma), [Soma Prime](https://wfsim.app/weapons/Soma_Prime), [Sonicor](https://wfsim.app/weapons/Sonicor), [Spirex Tenet](https://wfsim.app/weapons/Tenet_Spirex), [Sporothrix](https://wfsim.app/weapons/Sporothrix), [Sporothrix Coda](https://wfsim.app/weapons/Coda_Sporothrix), [Stradavar](https://wfsim.app/weapons/Stradavar), [Stradavar Prime](https://wfsim.app/weapons/Stradavar_Prime), [Strun](https://wfsim.app/weapons/Strun), [Strun Fantasma](https://wfsim.app/weapons/Strun_Wraith), [Strun Prime](https://wfsim.app/weapons/Strun_Prime), [Stubba](https://wfsim.app/weapons/Stubba), [Stubbas Gemelas Kuva](https://wfsim.app/weapons/Kuva_Twin_Stubbas), [Supra](https://wfsim.app/weapons/Supra), [Supra Vándalo](https://wfsim.app/weapons/Supra_Vandal), [Synapse](https://wfsim.app/weapons/Synapse), [Synapse Coda](https://wfsim.app/weapons/Coda_Synapse), [Tazicor](https://wfsim.app/weapons/Tazicor), [Tenora](https://wfsim.app/weapons/Tenora), [Tenora Prime](https://wfsim.app/weapons/Tenora_Prime), [Tetra](https://wfsim.app/weapons/Tetra), [Tetra Prisma](https://wfsim.app/weapons/Prisma_Tetra), [Tetra Tenet](https://wfsim.app/weapons/Tenet_Tetra), [Tigris](https://wfsim.app/weapons/Tigris), [Tigris Prime](https://wfsim.app/weapons/Tigris_Prime), [Tigris Sancti](https://wfsim.app/weapons/Sancti_Tigris), [Torid](https://wfsim.app/weapons/Torid), [Torxicas Dobles Coda](https://wfsim.app/weapons/Dual_Coda_Torxica), [Toxocyst Dobles](https://wfsim.app/weapons/Dual_Toxocyst), [Trumna](https://wfsim.app/weapons/Trumna), [Trumna Prime](https://wfsim.app/weapons/Trumna_Prime), [Vadarya Prime](https://wfsim.app/weapons/Vadarya_Prime), [Velocitus](https://wfsim.app/weapons/Velocitus), [Velox](https://wfsim.app/weapons/Velox), [Velox Prime](https://wfsim.app/weapons/Velox_Prime), [Verglas](https://wfsim.app/weapons/Verglas), [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime), [Vesper 77](https://wfsim.app/weapons/Vesper_77), [Vinquibus](https://wfsim.app/weapons/vinquibus), [Viper](https://wfsim.app/weapons/Viper), [Viper Fantasma](https://wfsim.app/weapons/Viper_Wraith), [Vipers gemelas](https://wfsim.app/weapons/Twin_Vipers), [Vipers gemelas Fantasma](https://wfsim.app/weapons/Twin_Vipers_Wraith), [Vondar](https://wfsim.app/weapons/Vondar), [Vulklok](https://wfsim.app/weapons/Vulklok), [Zarr](https://wfsim.app/weapons/Zarr), [Zarr Kuva](https://wfsim.app/weapons/Kuva_Zarr), [Zenith](https://wfsim.app/weapons/Zenith), [Zhuge](https://wfsim.app/weapons/Zhuge), [Zhuge Prime](https://wfsim.app/weapons/Zhuge_Prime), [Zymos](https://wfsim.app/weapons/Zymos)

### W = 0.4 (Humanoid net 1.43× · 6 non-melee)

[Snipetron](https://wfsim.app/weapons/Snipetron), [Snipetron Vándalo](https://wfsim.app/weapons/Snipetron_Vandal), [Vectis](https://wfsim.app/weapons/Vectis), [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime), [Vulkar](https://wfsim.app/weapons/Vulkar), [Vulkar Fantasma](https://wfsim.app/weapons/Vulkar_Wraith)

### W = 0.5 (Humanoid net 1.33× · 89 non-melee)

[Acrid](https://wfsim.app/weapons/Acrid), [Akbolto](https://wfsim.app/weapons/Akbolto), [Akbolto Prime](https://wfsim.app/weapons/Akbolto_Prime), [Akbolto Telos](https://wfsim.app/weapons/Telos_Akbolto), [Aklato](https://wfsim.app/weapons/Aklato), [Aklex](https://wfsim.app/weapons/Aklex), [Aklex Prime](https://wfsim.app/weapons/Aklex_Prime), [Akmagnus](https://wfsim.app/weapons/Akmagnus), [Akmagnus Prime](https://wfsim.app/weapons/Akmagnus_Prime), [Aksondol](https://wfsim.app/weapons/Aksondol), [Akvasto](https://wfsim.app/weapons/Akvasto), [Akvasto Prime](https://wfsim.app/weapons/Akvasto_Prime), [Ambassador](https://wfsim.app/weapons/Ambassador), [Athodai](https://wfsim.app/weapons/Athodai), [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime), [Attica](https://wfsim.app/weapons/Attica), [Ballistica](https://wfsim.app/weapons/Ballistica), [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime), [Ballistica Rakta](https://wfsim.app/weapons/Rakta_Ballistica), [Bolto](https://wfsim.app/weapons/Bolto), [Burston](https://wfsim.app/weapons/Burston), [Burston Prime](https://wfsim.app/weapons/Burston_Prime), [Catabolyst](https://wfsim.app/weapons/Catabolyst), [Catabolyst Coda](https://wfsim.app/weapons/Coda_Catabolyst), [Cyngas](https://wfsim.app/weapons/Cyngas), [Despair](https://wfsim.app/weapons/Despair), [Dex Sybaris](https://wfsim.app/weapons/Dex_Sybaris), [EFV-8 Mars](https://wfsim.app/weapons/EFV-8_Mars), [Ferrox](https://wfsim.app/weapons/Ferrox), [Ferrox Tenet](https://wfsim.app/weapons/Tenet_Ferrox), [Fusilai](https://wfsim.app/weapons/Fusilai), [Grimorio](https://wfsim.app/weapons/Grimoire), [Grinlok](https://wfsim.app/weapons/Grinlok), [Grinlok Prisma](https://wfsim.app/weapons/Prisma_Grinlok), [Haalvu](https://wfsim.app/weapons/Haalvu), [Hikou](https://wfsim.app/weapons/Hikou), [Hikou Prime](https://wfsim.app/weapons/Hikou_Prime), [Knell](https://wfsim.app/weapons/Knell), [Knell Prime](https://wfsim.app/weapons/Knell_Prime), [Kraken](https://wfsim.app/weapons/Kraken), [Kraken Kuva](https://wfsim.app/weapons/Kuva_Kraken), [Kunai](https://wfsim.app/weapons/Kunai), [Laetum](https://wfsim.app/weapons/Laetum), [Lato](https://wfsim.app/weapons/Lato), [Lato Prime](https://wfsim.app/weapons/Lato_Prime), [Lato Vándalo](https://wfsim.app/weapons/Lato_Vandal), [Latron](https://wfsim.app/weapons/Latron), [Latron Fantasma](https://wfsim.app/weapons/Latron_Wraith), [Latron Prime](https://wfsim.app/weapons/Latron_Prime), [Lenz](https://wfsim.app/weapons/Lenz), [Lenz Prisma](https://wfsim.app/weapons/Prisma_Lenz), [Lex](https://wfsim.app/weapons/Lex), [Lex Prime](https://wfsim.app/weapons/Lex_Prime), [Magnus](https://wfsim.app/weapons/Magnus), [Magnus Prime](https://wfsim.app/weapons/Magnus_Prime), [Marelok](https://wfsim.app/weapons/Marelok), [Marelok Vaykor](https://wfsim.app/weapons/Vaykor_Marelok), [Mausolon](https://wfsim.app/weapons/Mausolon), [MK1-Kunai](https://wfsim.app/weapons/MK1-Kunai), [Onos](https://wfsim.app/weapons/Onos), [Pandero](https://wfsim.app/weapons/Pandero), [Pandero Prime](https://wfsim.app/weapons/Pandero_Prime), [Phenmor](https://wfsim.app/weapons/Phenmor), [Plinx](https://wfsim.app/weapons/Plinx), [Plinx Tenet](https://wfsim.app/weapons/Tenet_Plinx), [Quellor](https://wfsim.app/weapons/Quellor), [Riot-848](https://wfsim.app/weapons/Riot-848), [Scisco Arca](https://wfsim.app/weapons/Arca_Scisco), [Sepulcrum](https://wfsim.app/weapons/Sepulcrum), [Sicarus](https://wfsim.app/weapons/Sicarus), [Sicarus Prime](https://wfsim.app/weapons/Sicarus_Prime), [Spira](https://wfsim.app/weapons/Spira), [Spira Prime](https://wfsim.app/weapons/Spira_Prime), [Steflos](https://wfsim.app/weapons/Steflos), [Steflos Prime](https://wfsim.app/weapons/Steflos_Prime), [Sybaris](https://wfsim.app/weapons/Sybaris), [Sybaris Prime](https://wfsim.app/weapons/Sybaris_Prime), [Thornbak](https://wfsim.app/weapons/Thornbak), [Tiberon](https://wfsim.app/weapons/Tiberon), [Tiberon Prime](https://wfsim.app/weapons/Tiberon_Prime), [Tysis](https://wfsim.app/weapons/Tysis), [Tysis Coda](https://wfsim.app/weapons/Coda_Tysis), [Vasto](https://wfsim.app/weapons/Vasto), [Vasto Prime](https://wfsim.app/weapons/Vasto_Prime), [Veldt](https://wfsim.app/weapons/Veldt), [Zakti](https://wfsim.app/weapons/Zakti), [Zakti Prime](https://wfsim.app/weapons/Zakti_Prime), [Zylok](https://wfsim.app/weapons/Zylok), [Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)

### W = 1.0 (Humanoid net 1.00× · 27 non-melee)

[Acceltra](https://wfsim.app/weapons/Acceltra), [Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime), [Akarius](https://wfsim.app/weapons/Akarius), [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime), [Cernos](https://wfsim.app/weapons/Cernos), [Cernos Mutalítica](https://wfsim.app/weapons/Mutalist_Cernos), [Cernos Prime](https://wfsim.app/weapons/Cernos_Prime), [Cernos Proboscis](https://wfsim.app/weapons/Proboscis_Cernos), [Cernos Rakta](https://wfsim.app/weapons/Rakta_Cernos), [Cinta](https://wfsim.app/weapons/Cinta), [Daikyu](https://wfsim.app/weapons/Daikyu), [Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime), [Dread](https://wfsim.app/weapons/Dread), [Evensong](https://wfsim.app/weapons/Evensong), [Lanka](https://wfsim.app/weapons/Lanka), [Miter](https://wfsim.app/weapons/Miter), [MK1-Paris](https://wfsim.app/weapons/MK1-Paris), [Nunchasa](https://wfsim.app/weapons/Nunchasa), [Opticor](https://wfsim.app/weapons/Opticor), [Opticor Vándalo](https://wfsim.app/weapons/Opticor_Vandal), [Paris](https://wfsim.app/weapons/Paris), [Paris Prime](https://wfsim.app/weapons/Paris_Prime), [Perigale](https://wfsim.app/weapons/Perigale), [Perigale Prime](https://wfsim.app/weapons/Perigale_Prime), [Rubico](https://wfsim.app/weapons/Rubico), [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime), [Vulcax](https://wfsim.app/weapons/Vulcax)

### W = 1.5 (Humanoid net 0.80× · 1 non-melee)

[Neutralizer](https://wfsim.app/weapons/Neutralizer)

