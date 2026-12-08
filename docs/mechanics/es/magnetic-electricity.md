# Estados Magnético y Electricidad

:::infobox
Elementos cubiertos | **Magnético** (Frío + Electricidad) · **Electricidad** (Primario) · **Gas** (modelo de bolsa radial compartida)
Reloj de Electricidad / Gas | Primer pulso instantáneo a los **0 s** (`t = 0..5 s`, **6 pulsos**), pulso fusionado con **temporizadores independientes de 6 s** (sin refresco)
Magnético prerruptura | **+100%** con 1 acumulación, `+25%`/acumulación hasta **+325%** (`4.25×`) con 10 acumulaciones contra Escudos y Sobreguardia
Base de ruptura Magnética | `Q = ReservaMáx × 0.5% × N`, normalizado por `÷ (1 + max(W, 0) × V) × A` (**menor `W` = mayor daño**)
Escalado de Daño de estado | **Cuadrático `S²`** en el DoT forzado de Electricidad por ruptura Magnética (se aplica en la Fase 1 y de nuevo en la Fase 2)
Ancla de cabeza `L` | La última acumulación de Electricidad / Gas fija **`L = 1 + DañoCabeza%`** y el crédito de baja por disparo a la cabeza para **toda la bolsa**
:::

> [!TLDR] Resumen rápido — 5 reglas que cambian cómo armas Magnético y Electricidad
> * **Romper Escudos/Sobreguardia con Magnético genera Electricidad**: Al romper con `N` acumulaciones de Magnético se dispara un paquete único de daño de Electricidad *además* de forzar 1 efecto ordinario de Electricidad dentro de la bolsa compartida del objetivo — usando **solo los mods del arma que rompe** (`+Electricidad%`, Daño de estado, Facción, Duración de estado; `+Magnético%` no hace nada).
> * **Un bono innato de punto débil `W` menor inflige MÁS daño de ruptura Magnética**: Como `W` está en el denominador (`2 ÷ (1 + W)` en humanoides), las armas con `W = 0` (**todas las cuerpo a cuerpo**, **Nukor Kuva**, **Amprex**) infligen **exactamente 2×** el daño de ruptura Magnética de las armas con `W = 1.0` (**Lanka**, **Rubico Prime**, **Nataruk**). Los mods de disparo a la cabeza nunca cambian `W`.
> * **`+Daño de estado` se aplica dos veces (`S²`) en los DoT de ruptura Magnética**: La Fase 1 multiplica por `S`, y el efecto forzado de Electricidad de la Fase 2 vuelve a multiplicar por `S` una segunda vez — **`+90%` Daño de estado (`S = 1.9`) multiplica los pulsos DoT de ruptura por `3.61×`**.
> * **El ÚLTIMO impacto de Electricidad (o Gas) ancla el bono a la cabeza `L` de toda la bolsa**: Las semillas previas a la cabeza quedan intactas, pero un solo efecto al cuerpo baja el segundo multiplicador de toda la bolsa a `L = 1.0` y desactiva el crédito de baja a la cabeza — mientras que acertar un efecto de Electricidad a la cabeza *después* de una ruptura Magnética eleva la enorme semilla de ruptura a **`L = 1 + DañoCabeza%`**.
> * **Electricidad NO se refresca como Calor**: Todas las acumulaciones se fusionan en un único número por pulso, pero cada acumulación caduca en su propio temporizador de 6 s y su aturdimiento de ~3 s no puede refrescarse mientras esté activo.

## Fórmulas clave {#key-formulas}

| Mecánica | Fórmula / Constante | Alcance y excepciones |
| --- | --- | --- |
| **Semilla de acumulación de Electricidad** | `Semilla_i = 0.5 × BaseMod × Crít × ParteImpacto_i × Facción × (1 + ModElec) × S` | Capturada por efecto; 6 pulsos en 6 s (`t = 0..5 s`, área de 3 m) |
| **Pulso de Electricidad / Gas** | `Pulso(t) = (∑ Semilla_i) × Facción × L_última × Mitigación(t)` | `L_última` usa la parte impactada de la acumulación **más reciente** (`1 + DañoCabeza%` vs `1.0`) |
| **Magnético prerruptura** | `+100%` (1 acumulación) + `25%`/acumulación extra → **`+325%` con 10 acumulaciones** | Multiplicativo solo contra Escudos y Sobreguardia (nunca Salud); bloquea regeneración |
| **Ruptura Magnética Fase 1** | `Q = ReservaMáx × 0.5% × N` · `Paquete1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`; humanoides `(V=1, A=2)` → neto **`2 ÷ (1 + W)`** |
| **Ruptura Magnética Fase 2** | 1 acumulación forzada de Electricidad (al cuerpo, fija `L_última = 1.0`): `Pulso = 0.5 × Paquete1 × S × (1 + ModElec) × F` | **Doble aplicación `S²`** en `+Daño de estado`; ignora `+Magnético%` |

---

## 1. Por qué Magnético y Electricidad comparten la misma tubería {#overview}

**Electricidad** es un elemento primario y **Magnético** (Frío + Electricidad) es un elemento combinado, pero a nivel de motor están estrechamente acoplados:

1. **Romper Escudos o Sobreguardia bajo Magnético genera Electricidad directamente**: un paquete inmediato de daño puro de Electricidad **más** una acumulación forzada de estado ordinario de Electricidad.
2. **Ambos entran en exactamente la misma bolsa consolidada de Electricidad**: el efecto forzado de ruptura comparte el reloj y el acumulador de la bolsa — y restablece temporalmente el ancla de zona corporal `L` de toda la bolsa al cuerpo (`1.0`).
3. **Electricidad y Gas comparten la «segunda capa de aterrizaje de disparo a la cabeza»**: son los únicos dos estados DoT cuyos pulsos aterrizan sobre una parte física del cuerpo, por lo que dominar las reglas del ancla de última acumulación de Electricidad explica Gas al mismo tiempo.

:::diagram mag-elec-pool

---

## 2. Estado de Electricidad (Cadena Tesla) {#electricity}

### Propiedades base y el tercer modelo de DoT {#electricity-base}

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

### Fórmula exacta de daño de Electricidad {#electricity-formula}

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

### Segunda capa de aterrizaje a la cabeza `L` y ancla de última acumulación {#headshot-anchor}

Los pulsos de Toxina, Calor, Cortante y Explosión no aterrizan en ninguna parte del cuerpo — las bonificaciones por disparo a la cabeza se aplican una sola vez dentro de la semilla inicial. **Solo los pulsos de Electricidad y Gas aterrizan sobre una parte corporal**, multiplicando *toda la bolsa consolidada* una segunda vez por **`L = 1 + DañoCabeza%`** cuando está anclada a la cabeza (arcanos **Cortacabezas Primaria** / **Precisión Secundaria**, evoluciones Incarnon de disparo a la cabeza; excluye mods de punto débil como **Agudeza primaria** / **Agudeza de pistola**).

* **Ejemplo (`+80%` daño por disparo a la cabeza)**: impacto estándar a la cabeza = `3 × 1.8 = 5.4×`. Los disparos a la cabeza de Toxina/Calor se quedan en **`5.4×`**, mientras que los de Electricidad y Gas alcanzan `5.4 × 1.8 =` **`9.72×`**.
* **Regla del ancla de última acumulación**:
  1. **Las semillas antiguas nunca se reducen**: las semillas previas de disparo a la cabeza o crítico a la cabeza conservan su captura completa.
  2. **La acumulación aplicada más recientemente fija `L` y el crédito de baja a la cabeza para toda la bolsa**: 10 efectos a la cabeza seguidos de 1 efecto al cuerpo desploman al instante toda la bolsa a `L = 1.0` (sin crédito de baja a la cabeza); 10 efectos al cuerpo seguidos de 1 efecto a la cabeza elevan las 11 acumulaciones a `L = 1 + DañoCabeza%` (y cuentan los pulsos letales como bajas por disparo a la cabeza).
* **Arcos a vecinos de 3 m**: Los vecinos reciben la semilla consolidada completa del huésped (incluido daño sembrado en cabeza) sin obtener icono de estado. Que un vecino también reciba `L` depende de la geometría 3D entre la parte del último efecto del huésped y la parte más cercana del vecino (~**5%** en poses de grupos anclados a la cabeza; **0%** / `L = 1.0` en arcos anclados al cuerpo o de ruptura Magnética en terreno plano). Los arcos de Electricidad se detienen de inmediato al morir el huésped.

> [!BUILD]
> En armas de Electricidad o Gas centradas en disparos a la cabeza (como **Laetum** con **Precisión Secundaria**), asegúrate de que tu último efecto dé en la cabeza: exactamente el mismo conteo de impactos (`2` a la cabeza + `1` al cuerpo) varía en un **`1.8×`** completo dependiendo únicamente de si el último efecto cayó en la cabeza o en el cuerpo.

:::example Ejemplo resuelto: El orden cabeza/cuerpo cambia los pulsos de Electricidad en 1.8×
**Configuración**: Forma base de **Laetum** (`160` base modificada, `2.2×` DC base), `+80%` disparo a la cabeza (`P = 5.4`, `L = 1.8`), `+200%` Electricidad (`×3`), objetivo sin armadura.
Semilla por acumulación (`× 0.5`): cuerpo sin crítico **`80`** · cabeza sin crítico **`432`** · crítico amarillo a la cabeza **`1,900.8`**.

| Secuencia de efectos | Fórmula de bolsa | Pulso mostrado | ¿Baja a la cabeza? |
| --- | --- | :---: | :---: |
| **Cabeza → Cabeza → Cuerpo** (sin crít.) | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **No** (último = cuerpo) |
| **Cuerpo → Cabeza → Cabeza** (sin crít.) | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **Sí** (último = cabeza) |
| **Cabeza (crít.) → Cabeza → Cuerpo** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **No** (conserva semilla crít., pierde `1.8×`) |
| **Cuerpo → Cuerpo → Cabeza (crít.)** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **Sí** (toda la bolsa recibe `1.8×`) |

Gas sigue exactamente la misma matemática.
:::

---

## 3. Gas vs. Electricidad {#gas-vs-electricity}

Gas (Calor + Toxina) comparte con Electricidad el **primer pulso instantáneo a los 0 s**, el modelo de **pulso fusionado / temporizadores independientes de 6 s**, el **ancla `L` de última acumulación** y el **crédito de baja del arma**, con 4 diferencias clave:

| Dimensión | Electricidad | Gas |
| --- | --- | --- |
| **Escalado con mods elementales** | **Sí** — `(1 + Electricidad%)` | **No** — ignora los mods de Calor y Toxina |
| **Límite de acumulaciones y radio** | **Ilimitado** · fijo **3 m** | **10 acumulaciones** · **3 m** + `0.3 m`/acumulación (máx. **6 m**) |
| **Tras morir el huésped** | Los arcos desaparecen al instante | **La nube permanece anclada y termina de pulsar** |
| **Control de masas** | Aturdimiento de ~3 s al huésped (sin refresco) | Ninguno |

---

## 4. Estado Magnético y efectos de ruptura en dos fases {#magnetic}

Magnético se resuelve en dos fases distintas: la **amplificación prerruptura** y el **estallido de ruptura en dos etapas**.

:::widget magnetic-break

### Fase 1: Prerruptura (Acumulaciones de disrupción Magnética) {#magnetic-disrupt}
* **Duración y límite**: **6 s** por acumulación, con tope de **10 acumulaciones** (reemplazo FIFO entre todas las fuentes).
* **Multiplicador a Escudos y Sobreguardia**: **+100%** (`2.00×`) con 1 acumulación, **+25%** por cada acumulación adicional, hasta **+325% (`4.25×`) con 10 acumulaciones**; además detiene la regeneración natural de escudos. Se aplica estrictamente a Escudos y Sobreguardia — nunca a la Salud.

### Fase 2: El momento de la ruptura (Fórmula de 4 pasos) {#magnetic-break}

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

### Los 5 niveles de bono innato de punto débil (`W`) {#weakpoint-tiers}

**`W`** es una propiedad innata oculta integrada en el perfil base de cada arma (heredada por formas Incarnon y disparos secundarios; **completamente inalterable por mods de disparo a la cabeza, Cortacabezas Primaria / Precisión Secundaria o evoluciones**). Como `W` aparece en el denominador `1 + max(W, 0) × V`, **un `W` menor produce mayor daño de ruptura Magnética**:

:::diagram mag-w-tiers

| `W` nativo | Mult. humanoide `2÷(1+W)` | % reserva a 10 acum. | Patrón de clase y armas representativas |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **Todas las cuerpo a cuerpo** (**Glaive Prime**, **Xoris**, **Harmony**, **Hate**, **Okina Prime**), mayoría de Archcañones (**Grattler**, **Imperator Vándalo**, **Ayanga Kuva**, **Corvas Prime**), rayos/lanzadores sin punto débil (**Amprex**, **Ignis Fantasma**, **Plasmor Arca Tenet**, **Ogris Kuva**, **Tonkor Kuva**, **Envoy Tenet**, **Stahlta**, **Scourge Prime**, **Nukor Kuva**, **Atomos**, **Gammacor**, **Kompressa Prime**, **Spectra Vándalo**, **Pox Coda**, **Angstrum Prisma**) |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | Rifles automáticos, escopetas, pistolas automáticas, armas de centinela (**Torid**, **Glaxion Tenet**, **Phantasma Prime**, **Boar Prime**, **Strun Prime**, **Felarx**, **Cedo Prime**, **Sobek Kuva**, **Bramma Kuva**, **Zarr Kuva**, **Chakkhurr Kuva**, **Braton Prime**, **Boltor Prime**, **Soma Prime**, **Cycron Tenet**, **Ocucor**, **Furis**, **Toxocyst Dobles**, **Epitaph Prime**, **Verglas Prime**, **Helstrum**) |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **Exactamente 6 francotiradores clásicos**: **Vectis / Vectis Prime**, **Vulkar / Vulkar Fantasma**, **Snipetron / Snipetron Vándalo** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | Rifles semiautomáticos/ráfaga, pistolas de precisión, cuchillos arrojadizos (**Phenmor**, **Burston Prime**, **Latron Prime**, **Sybaris Prime**, **Tiberon Prime**, **Lenz**, **Ferrox**, **Laetum**, **Lex Prime**, **Sicarus Prime**, **Knell Prime**, **Plinx Tenet**, **Catabolyst Coda**, **Athodai Prime**, **Grimorio**, **Marelok**, **Mausolon**, **Cyngas**) |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | Arcos, francotiradores/cañones de riel de alto nivel y excepciones explosivas (**Lanka**, **Rubico / Rubico Prime**, **Perigale Prime**, **Opticor Vándalo**, **Nataruk**, **Dread**, **Paris Prime**, **Cernos Prime**, **Daikyu Prime**, **Cinta**, **Miter**, **Acceltra Prime**, **Akarius Prime**) |

**Factores de punto débil por objetivo `(V, A)`**:
* **Humanoides estándar** (Artillero pesado, Tripulante, Thrax, Legacito): `V = 1.0, A = 2.0` → diferencia completa de `2×` entre `W = 0.0` y `W = 1.0`.
* **Demolisher Devourer**: `V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)` (los 5 niveles quedan dentro de un 5% de `2.00 × Q`).
* **Techrot Babau y Acólitos**: Omiten la normalización → **`1.00 × Q`** plano sin importar `W`.

### Interacción con bolsas de Electricidad a la cabeza {#headshot-pool-interaction}

Como el efecto forzado de Electricidad de la Etapa 2 entra en la bolsa compartida como **impacto al cuerpo**:
1. Romper baja temporalmente a `L = 1.0` cualquier bolsa de Electricidad previamente anclada a la cabeza (las semillas anteriores a la cabeza permanecen intactas).
2. Acierta **1 efecto ordinario de Electricidad a la cabeza tras la ruptura** para devolver toda la bolsa a `L = 1 + DañoCabeza%` — **amplificando incluso la enorme semilla de ruptura Magnética derivada de Escudos/Sobreguardia con tu bonificación de disparo a la cabeza**.

> [!BUILD]
> Para maximizar el daño de ruptura Magnética contra Sobreguardia Eximus en Camino de Acero: rompe con un arma de **`W = 0.0` o `W = 0.2`** equipada con **`+Daño de estado` (`S²`)** y **`+Electricidad%`** (nunca apiles `+Magnético%` esperando rupturas mayores), y luego conecta un efecto de Electricidad a la cabeza si llevas **Cortacabezas Primaria** o **Precisión Secundaria**.

---

## 5. Ejemplos de cálculo resueltos {#worked-examples}

:::example Ruptura de Sobreguardia paso a paso: Laetum (W=0.5) desde base hasta S² + Facción + ancla a la cabeza
**Objetivo**: Artillero pesado corrupto Eximus Nv. 50 en Camino de Acero (sin armadura, Sobreguardia máx. **`103,623`**, `V=1, A=2`) con **10 acumulaciones de Magnético**.
**Arma que rompe**: **Laetum** (`W = 0.5`, `+80%` disparo a la cabeza, `+200%` Magnético).

1. **Fuente bruta**: `Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **Normalización de punto débil**: `5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **Progresión capa por capa**:
   * **Sin mods relevantes** (sin Elec., sin S, sin Facción): Fase 1 **`6,908`** · Pulso Fase 2 **`3,454`** (6 pulsos = `20,724`; `+200%` Magnético y `+80%` disparo a la cabeza tienen 0 efecto aquí).
   * **`+165%` Electricidad**: Fase 1 sigue en **`6,908`** · Pulso Fase 2 `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**.
   * **Añadir `+90%` Daño de estado (`S = 1.9`)**: Fase 1 **`13,126`** (`1× S`) · Pulso Fase 2 **`33,044`** (`1.9² = 3.61×` sobre `9,153`).
   * **Añadir `+55%` Facción (`F = 1.55`)**: Fase 1 **`20,345`** · Pulso Fase 2 **`79,387`** (`F²`).
   * **Con `900` de Armadura** (`51.96%` RD, `× 0.4804`): Fase 1 **`9,774`** · Pulso Fase 2 **`38,138`**.
   * **Sin armadura + 1 efecto de Electricidad a la cabeza tras romper (`L = 1.8`)**: Solo la semilla de ruptura salta a **`142,897`/pulso**.
:::

:::example Los 5 niveles de W rompiendo el mismo Escudo de Tripulante Nv. 100 Camino de Acero (Escudo máx. 19,157 · 10 acum. · Q = 957.85)
| Nivel del arma que rompe | Norm `Q÷(1+W)` | Fase 1 base | Pulso Elec. base | `+165% Elec +90% S`: Fase 1 | `+165% Elec +90% S`: Pulso (`S²`) | Relación vs. `W=1.0` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**: **Nukor Kuva** / **Glaive Prime** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**: **Torid** / **Cycron Tenet** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**: **Vectis Prime** / **Vulkar Fantasma** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**: **Laetum** / **Burston Prime** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**: **Lanka** / **Rubico Prime** / **Nataruk** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

Comprobaciones por nivel y a 1 acumulación: **Nukor Kuva** (`W = 0`, 10 acumulaciones) pulsa `806` en Nv. 80 (`16,128` escudo), `661` con `-18%` de **Rotura de escudos** (`13,225`), `958` en Nv. 100 (`19,157`) y `1,097` en Nv. 120 (`21,948`). Con 1 acumulación sobre un Tripulante de `14,789` de escudo (`Q = 73.95`), **Gammacor** (`W = 0`) pulsa **`74`** frente a **Lanka** (`W = 1.0`) **`37`** (y `92` frente a `46` en un Tripulante de élite con `18,486` de escudo).
:::

:::example Comparativa de clases de objetivo (Humanoide vs. Demolisher Devourer vs. Babau/Acólito · Reserva 100k · 900 Armadura)
**Configuración**: `100,000` Escudo/Sobreguardia, 10 acumulaciones de Magnético (`Q = 5,000`), `+165%` Elec., `+90%` Daño de estado (`S = 1.9`), `+55%` Facción (`1.55`), `+80%` Disparo a la cabeza (`L = 1.8`), `900` Armadura (`× 0.4804`).

| Clase de objetivo `(V, A)` | `W` del arma | Norm | Fase 1 (Posarmadura) | Pulso cuerpo Fase 2 | Ancla cabeza posruptura (`L=1.8`) |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Humanoide estándar** (`V=1.0, A=2.0`) | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| Igual | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| Igual | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **Demolisher Devourer** (`V=0.05, A=2.0`) | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **Techrot Babau / Acólitos** (`1.0 × Q`) | Cualquier `W` | 5,000 *(×1)* | **7,074** | **27,603** | **49,686** |
:::

---

## 6. Comparativa de referencia rápida {#quick-reference}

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

## 7. Mitos comunes vs. Realidad {#misconceptions}

> [!MYTH]
> **Myth**: La ruptura Magnética siempre inflige un 3%/acumulación del Escudo o Sobreguardia máximos, de forma idéntica en todas las armas.
> **Reality**: El coeficiente base es **0.5%/acumulación**, dividido por `1 + max(W, 0) × V` y multiplicado por el factor del objetivo `A`. En humanoides (`2 ÷ (1 + W)`), **las armas con `W = 0` (todas las cuerpo a cuerpo, Nukor Kuva) infligen el doble** de daño de ruptura que **las armas con `W = 1.0` (Lanka, Rubico Prime)**.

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
