# Multidisparo especial y proyectiles asimétricos

:::infobox
Regla básica | El multidisparo normal añade instancias idénticas (`M×`). **6 clases especiales** cambian las estadísticas por perdigón, convierten el multidisparo en daño o lo ignoran
Proyectiles asimétricos | **`MultiShotProjectileType`** cambia el tipo de proyectil a partir de `#2+` (o `#11+` en **Detron Tenet**) en **4 armas / 5 formas**
Mayor trampa | En **Latron Prime** Incarnon, los proyectiles `#2+` pasan de `140` de daño radial (`44%/3.4×`) a los `80` del **Latron** básico (`32%/3.0×`). **Latron Fantasma** conserva sus valores
Multidisparo → daño | **Arbucep** y **Vondar** nunca añaden proyectiles. El multidisparo multiplica linealmente el daño directo, el de área y la base del DoT (`M ÷ 6`), sin tiradas de estado adicionales
Área sin multidisparo | **17 formas de impacto instantáneo con daño de área** (**Braton** / **Burston** / **Zylok** Incarnon, **Trumna**, **Opticor**) producen **1 explosión por disparo** con cualquier multidisparo
En combate | Los perdigones viajan juntos. Si el primero mata, el cuerpo absorbe el resto. Con **atravesamiento** se vuelve a tirar el multidisparo por cuerpo. Explosión descarta las acumulaciones que excedan de 10
:::

> [!TLDR] 5 reglas que cambian cómo equipas mods de multidisparo
> * **Los proyectiles extra de Latron Prime Incarnon usan las estadísticas del Latron básico**. El proyectil `#1` lanza la onda Prime (`140` de daño radial, `44%` de probabilidad crítica, `3.4×` de daño crítico, `30%` de probabilidad de estado), pero **todos los adicionales (`#2+`) usan los valores básicos** (`80` radial, `32%` de probabilidad crítica, `3.0×` de daño crítico, `24%` de estado). Con mods de crítico solo infligen el **`38.1%`** del daño radial de `#1`. **Latron Fantasma** Incarnon conserva sus valores y supera a **Latron Prime** con mods de crítico por encima de `M = 1.37` en daño total (`M = 1.58` en daño radial).
> * **En Detron Tenet, invertir en crítico convierte la ventaja en desventaja**. Sus 10 perdigones básicos infligen `26` de Radiación (`18%` de probabilidad crítica, `2.0×` de daño crítico, caída a `26–52 m`). Cada perdigón añadido por mods (`#11+`) usa los valores del **Detron** básico (`40` de Radiación, `4%` de probabilidad crítica, `1.5×` de daño crítico, caída a `13–26 m`). Sin mods de crítico, el disparo principal supera la progresión lineal en **`+23%` de daño bruto**. Con mods de crítico pierde **`-20.6%`** con `+290%` de multidisparo. **La ráfaga alternativa del cargador no cambia de proyectil** y conserva `18% / 2.0×` en cada perdigón.
> * **En Archwing, el daño de Grattler Kuva crece más que linealmente (`+48.8%` por proyectil adicional)**. El proyectil `#1` inflige `50 + 155 = 205` (`27% / 2.1×`) y los `#2+` infligen `100 + 205 = 305` (`25% / 2.0×`). Así, **Munición doble Prime** (`+110%`) multiplica el daño por **`2.58×`** en vez de `2.10×`. Al **Grattler** básico en Archwing le ocurre lo contrario (`535 → 305`, `-43.0%`).
> * **Las explosiones de impacto instantáneo ignoran el multidisparo pese a lo que indica el Arsenal**. En **17 formas**, entre ellas **Braton Prime**, **Burston Prime** y **Zylok Prime** Incarnon, **Trumna Prime** y **Opticor Vándalo**, el Arsenal multiplica el daño de la explosión por el multidisparo. En el juego hay **exactamente 1 explosión por disparo**. Con `M = 3.3`, el daño total de **Zylok Prime** Incarnon solo se multiplica por **`1.96×`** (pérdida de `-40.7%`).
> * **Arbucep y Vondar convierten el multidisparo en un multiplicador continuo de daño sin tiradas de estado extra**. Nunca disparan un 7.º proyectil. El multidisparo multiplica la `Base modificada` del impacto directo, la explosión y el DoT por `M ÷ 6`, sin tiradas para la parte fraccionaria ni cambios en la frecuencia de los estados.

## Fórmulas clave {#key-formulas}

| Clase especial | Fórmula efectiva | Alcance y excepciones |
| --- | --- | --- |
| **Proyectiles asimétricos `MultiShotProjectileType`** | `Shot = B × D_own + (M - B) × D_ms` (`M ≥ B`) | **4 armas / 5 formas** (**Latron Prime** Incarnon, **Detron Tenet** principal, **Grattler Kuva** en atmósfera y Archwing, **Grattler** en Archwing). Otras **23** armas usan copias con cambios solo visuales o sonoros y estadísticas idénticas |
| **Multidisparo → daño** | `Dmg_per_missile = Base × (M ÷ B)` · `SC = unchanged` | **Arbucep** (`B = 6`), ambos modos de **Vondar** (`B = 6`). Factor continuo fijo que llega a la base del DoT sin estados extra |
| **Área de impacto instantáneo (`takes_multishot: false`)** | `Shot = M × D_direct + 1 × D_radial` | **17 formas** (**Braton/Burston/Zylok** Incarnon, **Trumna**, **Opticor**, **Ambassador**, **Battacor**) + **5** lanzamientos o ataques alternativos |
| **Rayo central fijo** | `Beams = 1 + (B - 1) × (1 + MS)` | **Phantasma / Phantasma Prime** (`B = 6`), **Phage** (`B = 7`). El rayo central se mantiene en `1×` |
| **Orbe único** | `Orbs = 1` · `Bodies_per_pulse = floor(3 × M)` · `Blast = 1×` | Disparo alternativo de **Grimorio**. Siempre 1 orbe, más objetivos encadenados por pulso (`100%` de daño por salto) |
| **DoT de rayos fusionados** | `Direct × M` · `Status × M` → **`DoT × M²`** (borde de esfera `1×`) | Todos los rayos continuos (ver [Armas de rayo](/es/mechanics/beam-weapons)). **31** esferas terminales permanecen en `1×` |

---

## 1. Multidisparo normal y 6 clases especiales {#overview}

En un arma normal con multidisparo base `B` y modificado `M = B × (1 + MS)` se aplican estas reglas.
* Cada disparo genera `floor(M)` proyectiles garantizados y tiene una probabilidad `fract(M)` de añadir uno más. Con `M = 2.3` salen `2` proyectiles el `70%` de las veces y `3` el `30%`.
* Todos tienen **el mismo daño, probabilidad crítica, multiplicador crítico, probabilidad de estado, caída de daño y explosión radial**.

En el motor Evolution hay **seis clases de mecánicas que rompen la progresión uniforme `M×`**.

:::diagram multishot-split

| Clase | Regla del motor | Impacto directo | Explosión / propagación | Frecuencia de estado | Armas destacadas |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · Proyectiles asimétricos** | `MultiShotProjectileType` en perdigones `> B` | Original o extra | Original o extra | `SC` original o extra | **Latron Prime** (Incarnon), **Detron Tenet**, **Grattler Kuva**, **Grattler** |
| **2 · Multidisparo → daño** | Factor fijo `M ÷ B` (`B` disparos) | Lineal con `M` (sin azar) | Lineal con `M` (incluye DoT) | **`1×` (fija)** | **Arbucep**, **Vondar** |
| **3 · Área sin multidisparo** | `takes_multishot: false` en daño radial / ataque | Aumenta `M×` | **`1×` por disparo** | Directo `M×`, área `1×` | **Braton / Burston / Zylok** Incarnon, **Trumna**, **Opticor**, **Ferrox** |
| **4 · Rayo central fijo** | `1 + (B - 1) × (1 + MS)` | Algo inferior al lineal | — | Según los rayos (DoT `M²`) | **Phantasma / Phantasma Prime**, **Phage** |
| **5 · Orbe único / límite de masas** | `1` orbe amplía la cadena / se descarta el exceso | `1` entidad | `floor(3 × M)` objetivos / límite | Por cadena / limitada | **Grimorio** alternativo, **Stug / Incarnon** |
| **6 · Rayo fusionado y esfera** | Fusión en la misma víctima, `radius_takes_multishot: false` | `M×` (1 tirada crítica) | Borde **`1×`** | **DoT `M²`** directo | **Torid** Incarnon, **Ignis Fantasma**, **Boar Prime** Incarnon |

---

## 2. Proyectiles asimétricos de multidisparo (`MultiShotProjectileType`) {#asymmetric-projectiles}

El comportamiento de disparo de proyectiles de Warframe (`LotusWeaponProjectileFireBehavior`) define dos campos distintos.
* **`projectileType`** genera los proyectiles propios del arma según `fireIterations` (de `1` a `B`).
* **`MultiShotProjectileType`** genera **cada proyectil adicional creado por las bonificaciones de multidisparo** (de `B + 1` a `N`).

¿Para qué sirve este campo? En **27 armas de jugador**, los desarrolladores crearon copias simplificadas `...MS` para quitar las estelas de partículas y los bucles de sonido de los proyectiles extra. En **23 de ellas**, la copia `...MS` conserva todos los valores de combate. En **4 armas (5 formas de uso)**, `MultiShotProjectileType` apunta a **otro proyectil**, por lo general heredado de una versión anterior sin mejoras Prime ni de adversario. Por eso los proyectiles extra pueden tener **valores completamente distintos de daño, crítico, estado o caída de daño**.

:::widget multishot-asymmetry

### Latron Prime y Latron Fantasma en forma Incarnon {#latron-prime}

La mayor trampa del arsenal está en **Latron Prime** Incarnon.
* **Latron Prime** Incarnon usa `projectileType = PrimeLatronIncarnonAltFireWaveProj` y `MultiShotProjectileType = LatronIncAltFireWaveMSProj` (¡la onda del **Latron básico**!).
* **Latron Fantasma** Incarnon deja `MultiShotProjectileType = ""`. Así **todos los proyectiles conservan las estadísticas de la variante Fantasma**. La evolución II también aporta `+12` de daño base frente a `+6` de Prime.

| Arma y proyectil | Directo (Impacto) | Radial (Perforación + Calor) | Prob. crítica | Mult. crítico | Prob. de estado | Daño radial medio con mods de crítico (`+200%` prob. / `+120%` daño) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Latron Prime** Incarnon — **Proyectil `#1`** | `50` | **`140`** (`70 + 70`) | **`44%`** | **`3.4×`** | **`30%`** | **`1,337.5`** (`100%`) |
| **Latron Prime** Incarnon — **Proyectiles `#2+`** | `50` | **`80`** (`40 + 40`, **`-42.9%`**) | **`32%`** | **`3.0×`** | **`24%`** | **`510.1`** (**`38.1%`** de `#1`!) |
| **Latron Fantasma** Incarnon — **Todos los proyectiles** | `50` | **`100`** (`50 + 50`) | **`48%`** | **`3.4×`** | **`28%`** | **`1,033.1`** (sin pérdida) |
| **Latron** Incarnon — **Todos los proyectiles** | `50` | `80` (`40 + 40`) | `32%` | `3.0×` | `24%` | `510.1` |

* **Las evoluciones con bonificaciones fijas afectan a ambos tipos**. **Riddled Target** (`+6` de daño base en Prime) deja `#1` en `56 + 146` y `#2+` en `56 + 86`. **Critical Parallel** (`+24%` de probabilidad crítica base y `+0.2×` de daño crítico base) eleva `#1` a `68% / 3.6×` y `#2+` a `56% / 3.2×`. Así reduce ligeramente la diferencia de críticos sin alterar la de daño radial (`140` frente a `80`).

:::example Comparación de Latron Prime y Latron Fantasma Incarnon (+200% de probabilidad crítica, +120% de daño crítico)
Con **Retraso crítico** (`+200%` de probabilidad crítica) y **Sentido vital** (`+120%` de daño crítico), sin contar las evoluciones de daño base (`+6` Prime frente a `+12` Fantasma) ni el `+10%` de cadencia superior de Fantasma (`3.67` frente a `3.33`).

| Multidisparo `M` | Radial de **Latron Prime** | Escala de Prime frente a `M` | Radial de **Latron Fantasma** | Fantasma frente a Prime (radial) | Fantasma frente a Prime (total por disparo) |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **`1.0`** (sin multidisparo / **Agudeza primaria**) | **`1,337.5`** | `1.00×` | `1,033.1` | `-22.8%` | `-14.6%` |
| **`1.9`** (**Cámara dividida** `+90%`) | `1,796.6` | `1.34×` (`-29.3%` de pérdida) | **`1,962.9`** | **`+9.3%`** | **`+15.0%`** |
| **`3.3`** (**Cámara Galvanizada** al máximo) | `2,510.7` | **`1.88×`** (`-43.1%` de pérdida) | **`3,409.3`** | **`+35.8%`** | **`+37.4%`** |

* **Punto de cruce por disparo**. **Latron Fantasma** supera a **Latron Prime** a partir de **`M = 1.37`** en daño total (**`M = 1.58`** en daño radial), incluso antes de alcanzar el bono completo de **Cámara dividida**. La cadencia de `3.67` frente a `3.33` y el daño de evolución II de `+12` frente a `+6` amplían aún más su ventaja en DPS sostenido.
:::

> [!BUILD]
> En **Latron Prime** Incarnon, **Cámara Galvanizada** (`+230%` de multidisparo) solo da `~2.05×` de daño total en vez de `3.30×` (`~1.88×` radial). Para combinar **multidisparo y rebotes con daño radial**, **Latron Fantasma** Incarnon es superior por encima de `M = 1.6`. Si prefieres **Latron Prime**, usa **Agudeza primaria** (fija el multidisparo en `1.0` y concentra el `100%` del daño en el proyectil de `44% / 3.4×`, el `#1`) o una configuración precisa de puntos débiles y reducción de armadura para evitar la pérdida radial del `62%` en los proyectiles `#2+`.

### Detron Tenet — disparo principal y ráfaga del cargador {#tenet-detron}

En **Detron Tenet** se ve mejor que en ninguna otra arma de Warframe cómo el multidisparo puede **pasar de ventaja a desventaja**.
* El **disparo principal** (`fireIterations = 10`) usa `MultiShotProjectileType = .../CorpusHandShotgun/CannonProjectileMS` (¡del **Detron** básico!). Los perdigones **`#1–#10`** usan las estadísticas de **Detron Tenet** y los **`#11+`** las de **Detron**. Estos últimos tienen **más Radiación base (`40` frente a `26`, `+53.8%`), mucho menos crítico (`4% / 1.5×` frente a `18% / 2.0×`) y la mitad de alcance antes de la caída de daño (`13–26 m` frente a `26–52 m`)**.
* La **ráfaga alternativa del cargador** usa `MultiShotProjectileType = ""`. **Cada perdigón conserva `26` de Radiación, `18%` de probabilidad crítica, `2.0×` de daño crítico, `10%` de estado y caída a `26–52 m`**.
* La bonificación de valencia del progenitor y los mods se aplican a ambos tipos. Con `+50%` de Calor del progenitor, `#1–#10` pasan a `39` de daño base y `#11+` a `60`.

| Modo y perdigones | Radiación base | Prob. crítica | Mult. crítico | Estado | Caída (daño mín.) | Media sin mods por perdigón | Media con crítico (`+187%` prob. / `+110%` daño) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Principal — Perdigones `#1–#10`** (y toda la **ráfaga del cargador**) | `26` | **`18%`** | **`2.0×`** | `10%` | `26–52 m` (`18`) | `30.68` | **`68.98`** |
| **Principal — Perdigones `#11+`** (multidisparo) | **`40`** (`+53.8%`) | **`4%`** (`-78%`) | **`1.5×`** | `9%` | **`13–26 m`** (`14`) | **`40.80`** (`+33.0%`) | **`49.87`** (`-27.7%`) |

:::example Detron Tenet con y sin mods de crítico (+230% y +290% de multidisparo)
* **Configuración de daño bruto o estado** (sin mods de crítico)
  * Con `+230%` de multidisparo (`33` perdigones = `10` propios + `23` extra), el disparo principal promedia `10 × 30.68 + 23 × 40.80 =` **`1,245.2`** (`4.06×` del daño base, **`+23.0%` más** que los `1,012.4` por cartucho de la ráfaga).
* **Configuración de crítico** (**Gambito de pistola Prime** `+187%` + **Rompeobjetivos Prime** `+110%`)
  * Con `+290%` de multidisparo (**Difusión Galvanizada** `+230%` + **Torrente letal** `+60%` = `39` perdigones), **`29` de `39` perdigones (`74.4%`) solo tienen `4%` de probabilidad crítica y `1.5×` de daño crítico**. El disparo principal promedia `10 × 68.98 + 29 × 49.87 =` **`2,136.1`** (`3.10×`), frente a `2,690.3` (`3.90×`) de la ráfaga. La pérdida de **`-20.6%` por cartucho** aumenta más allá de `13 m` por la caída a `13–26 m`.
:::

> [!BUILD]
> Para el disparo principal de **Detron Tenet**, usa **daño elemental bruto, estado o Empoderamiento de Cascadia** a corta distancia (`<13 m`) para aprovechar los `40` de Radiación base de los perdigones `#11+`. Reserva los **mods de crítico** para la **ráfaga alternativa** (o **Agudeza de pistola** si apuntas a puntos débiles), donde el `100%` de los perdigones conserva `18%` de probabilidad crítica y `2.0×` de daño crítico.

### Grattler Kuva y Grattler en atmósfera y Archwing {#grattler-family}

Ambos cañones de Archwing Grattler heredan el proyectil de multidisparo de Archwing (`GrattlerWavProjSpaceMS`, `100` directo + `205` de Explosión, `25%` de probabilidad crítica, `2.0×` de daño crítico y `25%` de estado), con **efectos opuestos** según la variante.

| Variante y entorno | Proyectil `#1` (directo + Explosión) | Crítico / estado `#1` | Proyectiles `#2+` (directo + Explosión) | Crítico / estado `#2+` | Relación (`#2+ ÷ #1`) | **Munición doble Prime** (`+110%`, `M = 2.1`) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Grattler Kuva** (atmósfera) | `140 + 235 = 375` | `27% / 2.0× / 27%` | `140 + 235 = 375` | **`25% / 2.0× / 25%`** | `0.984×` (`-1.6%`) | `2.08×` (casi lineal) |
| **Grattler Kuva** (Archwing) | `50 + 155 = 205` | `27% / 2.1× / 27%` | **`100 + 205 = 305`** (`+48.8%`) | `25% / 2.0× / 25%` | **`1.434×`** (**superlineal**) | **`2.58×`** (`+22.7%` adicional) |
| **Grattler** (Archwing) | `225 + 310 = 535` | `25% / 2.0× / 25%` | **`100 + 205 = 305`** (`-43.0%`) | `25% / 2.0× / 25%` | **`0.570×`** (`-43.0%` de pérdida) | **`1.63×`** (`-22.5%` de pérdida) |
| **Grattler** (atmósfera) | `225 + 310 = 535` | `25% / 2.0× / 25%` | *Sin sustitución* | *Idénticos* | `1.000×` | `2.10×` (exacto) |

* En **Archwing**, el proyectil principal de **Grattler Kuva** baja a `50 + 155`, pero `MultiShotProjectileType` sigue apuntando a `GrattlerWavProjSpaceMS` (`100 + 205`). ¡Cada proyectil extra inflige **`+43.4%` más de daño**!

### 23 armas verificadas donde `MultiShotProjectileType` solo cambia los efectos {#vfx-clones}

La revisión completa de la base de datos de armas del cliente confirma que **otras 23 armas de jugador** usan `MultiShotProjectileType` solo para quitar estelas o sonido. **Daño, crítico, estado y caída coinciden al 100%**.
* **Primarias (15)**: **Bramma Kuva**, **Drakgoon**, **Cernos Mutalítica**, **Bubonico**, **Bubonico Coda**, **Paracyst**, **Basmu**, **Shedu**, **Nataruk** (cargado), **Alternox**, **Alternox Prime**, **Panthera Prime**, **Phantasma** (alternativo), **Phantasma Prime** (alternativo), **Latron** (Incarnon).
* **Secundarias (8)**: **Detron**, **Detron Mara**, **Kulstar**, **Hystrix** (los 4 tipos de púas), **Hystrix Prime** (los 4 tipos de púas), **Kompressa**, **Kompressa Prime**, **Laetum** (Incarnon).

Si tu arma figura en este grupo, sus proyectiles de multidisparo **no sufren ninguna penalización oculta**.

---

## 3. Conversión de multidisparo en daño (`Arbucep` y `Vondar`) {#multishot-to-damage}

Dos armas usan esta regla. **Arbucep** (`B = 6`, seis misiles de elementos fijos — Explosión, Corrosivo, Gas, Magnético, Radiación y Viral) y **Vondar** (`B = 6`, tanto la onda de escopeta principal como la salva teledirigida alternativa) tienen `multishot_adds_damage: true`.

```text
Proyectiles disparados = B (siempre 6, nunca 7+)
Factor de daño por proyectil = M ÷ B = 1 + MS%   (factor continuo exacto, sin tirada)
Base modificada del impacto directo, la explosión y el DoT × (1 + MS%)
Probabilidad de estado por misil = SIN CAMBIOS (1×, NO se multiplica por M)
```

1. **Sin azar en la parte fraccionaria**. Con `+110%` de multidisparo (`M = 12.6`), un arma normal de 6 perdigones dispara `12` (`40%`) o `13` (`60%`). **Arbucep** dispara `6` misiles con un multiplicador exacto de **`2.10×`** cada uno.
2. **Afecta a la base del DoT (`Base modificada`)**. Las pruebas en el juego con **Arbucep** (`+110%` de multidisparo, punto débil al Gas `×1.5`) confirman que la explosión del misil de Gas pasa de `228 × 1.5 = 342` a `228 × 2.1 × 1.5 =` **`718`** y cada pulso del DoT de Gas alcanza `0.5 × (228 × 2.1 + 1) × 1.5 =` **`360`**. El factor `2.1×` entra completo en la base del DoT.
3. **Sin tiradas de estado ni activaciones por impacto extra**. En las armas de rayo, el pulso fusionado multiplica el daño base y la probabilidad de estado, lo que da DoT de `M²`. **Arbucep** y **Vondar** mantienen fija la probabilidad por misil (`34.9%` en **Arbucep**, `11%` en **Vondar**). El daño directo y el DoT crecen **linealmente (`1 + MS%`)** sin acelerar la acumulación de estados ni la carga de medidores por impacto.

> [!BUILD]
> En **Arbucep** y **Vondar**, el multidisparo sigue siendo un **multiplicador de daño independiente**, incluido el DoT. Equípalo siempre, pero recuerda que no acelera la carga de 18 impactos del disparo alternativo de **Vondar** ni duplica los estados por disparo.

---

## 4. Explosiones y ataques que ignoran el multidisparo (`takes_multishot: false`) {#no-multishot-aoe}

### Daño de área de impacto instantáneo — 1 explosión por disparo {#hitscan-aoe}

En **17 formas de armas a distancia de impacto instantáneo con daño de área**, el impacto directo aumenta normalmente con el multidisparo (`M×`), pero **la explosión radial ocurre exactamente una vez por disparo (`1×`)**. El Arsenal multiplica erróneamente el daño radial por `M`.

```text
Daño medio real por disparo = M × D_direct + 1 × D_radial
Eficiencia del multidisparo = (M × D_direct + D_radial) ÷ (M × (D_direct + D_radial))
```

| Familia (17 formas) | Base directa | Base radial (`1×` por disparo) | Radio | Valor nominal `M = 3.3` | **Factor real con `M = 3.3`** | Pérdida de eficiencia |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Zylok Prime** (Incarnon) · **Zylok** (Incarnon) | `500` · `400` | **`700`** · **`600`** | `6.0 m` | `3.30×` | **`1.96×`** · **`1.92×`** | **`-40.7%`** · **`-41.8%`** |
| **Braton** / **MK1-Braton** / **Braton Prime** / **Braton Vándalo** (Incarnon) | `50`–`70` | **`50`–`70`** (`50%` del total) | `3.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **Burston** / **Burston Prime** (Incarnon) | `3` · `13` | **`3` · `13`** (`50%` del total) | `2.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **Battacor** (cargado) | `624` | **`624`** (`50%` del total) | `3.4 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **Ambassador** (cargado) | `600` | **`800`** (`57%` del total) | `6.0 m` | `3.30×` | **`1.99×`** | **`-39.8%`** |
| **Trumna** / **Trumna Prime** (principal) | `82` · `85` | **`50`** | `1.6 m` | `3.30×` | **`2.43×`–`2.45×`** | **`-25.8%`** |
| **Opticor** / **Opticor Vándalo** (cargado y rápido) | `1000` · `400` | **`400` · `200`** | `6.0` / `4.6 m` | `3.30×` | **`2.64×` · `2.53×`** | **`-20.0%`–`-23.2%`** |

* **Medición en el juego**. En **Braton Prime** Incarnon con `M = 2.5`, la ráfaga mínima de dos cartuchos produce unos `5` impactos directos y **exactamente `2` explosiones**, 1 por disparo, nunca 1 por perdigón.

### Lanzamientos, ataques especiales y esferas de rayo sin multiplicación {#non-scaling-attacks}

1. **5 ataques completos con `takes_multishot: false`**. **Ferrox** (lanzamiento), **Ferrox Tenet** (lanzamiento), **Scourge** (lanzamiento), **Scourge Prime** (lanzamiento) y **Enkaus** (disparo alternativo) ignoran por completo el multidisparo. Sus mods añaden `0%` de daño al lanzamiento de lanza o al despliegue alternativo.
2. **31 esferas terminales de rayo (`radius_takes_multishot: false`)**. En rayos continuos con área de efecto al final, como **Torid** Incarnon (esfera de `2.3 m`), **Ignis Fantasma**, **Boar Prime** Incarnon, **Glaxion Vándalo**, **Gaze** (principal) y **Catabolyst**, solo el objetivo directo recibe el multidisparo fusionado `M`. Los enemigos alcanzados solo por el borde de la esfera y las cadenas que parten de ellos se mantienen en **`1×`**. Consulta [Armas de rayo](/es/mechanics/beam-weapons) para ver todas las reglas.

> [!BUILD]
> En **Zylok Prime** Incarnon, el `58%` del daño base procede de la explosión de Calor a `1×`. Por eso **Agudeza de pistola** (`+350%` de daño y probabilidad crítica en puntos débiles, multidisparo fijo en `1.0`) compite mucho mejor con **Difusión Galvanizada** de lo que sugiere el Arsenal. El multidisparo solo multiplica los `500` de daño directo y deja intactos los `700` de la explosión.

---

## 5. Crecimiento no proporcional — rayo central, orbe único y límite de masas {#non-proportional}

### Rayo central fijo (`Phantasma` y `Phage`) {#center-beam}

En las escopetas de varios rayos, **1 rayo central** queda fuera del cálculo. El multidisparo solo multiplica el anillo exterior.

```text
Rayos efectivos = 1 + (B - 1) × (1 + MS%)
```

| Arma | Base `B` (exteriores + central) | Con `+120%` de multidisparo (`2.2×`) | Previsión lineal | Con `+230%` de multidisparo (`3.3×`) | Previsión lineal |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Phantasma** / **Phantasma Prime** | `6` (`5 + 1`) | **`12.0`** (`2.00×`) | `13.2` (`-9.1%`) | **`17.5`** (`2.92×`) | `19.8` (`-11.6%`) |
| **Phage** | `7` (`6 + 1`) | **`14.2`** (`2.03×`) | `15.4` (`-7.8%`) | **`20.8`** (`2.97×`) | `23.1` (`-10.0%`) |

Los rayos continuos fusionan los `12.0` o `17.5` rayos en 1 pulso (DoT `M²`). El multidisparo sigue siendo la estadística más potente en ambas armas, solo un `8–12%` por debajo del cálculo simple `B × (1 + MS)`.

### De multidisparo a cadena con un solo orbe (disparo alternativo de `Grimorio`) {#grimoire-orb}

El disparo alternativo de **Grimorio** siempre lanza **exactamente 1 orbe** (nunca 2 o más). Genera **1 explosión fija de `200` de Electricidad (`takes_multishot: false`)** al cabo de `6 s`. El multidisparo aumenta el número de enemigos alcanzados en cada pulso de `1 s`, incluido el objetivo principal del orbe. Cada salto conserva el `100%` del daño.

```text
Objetivos por pulso = floor(3 × M)
```

| Multidisparo `M` | `1.0` | `1.6` | `2.1` | `2.7` | `3.6` | `3.9` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Objetivos por pulso (medido)** | **`3`** | **`4`** | **`6`** | **`8`** | **`10`** | **`11`** |

* Contra **un solo objetivo**, el multidisparo añade `0%` de daño al orbe alternativo de **Grimorio** (cada pulso alcanza a ese único enemigo 1 vez). En **grupos**, cada `+1.0` de multidisparo añade `3` impactos por segundo de `280` de Electricidad sin reducción y con estado de Electricidad garantizado. También multiplica directamente las acumulaciones de los mods de invocación del tomo.

### Espera y pérdida de acumulaciones sobrantes (`Stug` y `Stug` Incarnon) {#stug-blobs}

En **Stug** (máximo `10` acumulaciones) y **Stug** Incarnon (máximo `5`), los proyectiles se fusionan al contacto en una sola masa adherida. Si un disparo supera el límite al formarla (por ejemplo, `M > 10` en la versión básica o `M > 5` en Incarnon), **se descartan las acumulaciones sobrantes sin detonar la masa al instante**. Aunque nazca llena, espera los `1.5 s` completos antes de explotar.

---

## 6. Reglas en combate y errores al elegir mods {#runtime-rules}

### Los perdigones viajan juntos — cadáveres y atravesamiento {#rides-the-round}

Las pruebas en el juego aclaran cómo interactúa el multidisparo con la muerte del objetivo, las ráfagas y el **atravesamiento**.
1. **El objetivo muerto absorbe el resto del cartucho**. Todos los perdigones de un cartucho siguen la misma trayectoria y se procesan en orden. Si el perdigón `#1` mata al enemigo, el cuerpo absorbe los perdigones `#2..N` de ese cartucho. No alcanzan a los enemigos de detrás, aunque la explosión radial de `#1` sigue alcanzando a los vecinos vivos.
2. **El cadáver absorbe la ráfaga como un único disparo**. Una ráfaga de 3 cartuchos de **Burston** contra un enemigo delante con 1 punto de salud gasta 3 cartuchos y solo mata al primero salvo que tengas **atravesamiento**.
3. **El atravesamiento vuelve a tirar el multidisparo por cada cuerpo**. Si el disparo atraviesa al enemigo A y llega al B, B recibe su propia tirada de multidisparo con comprobaciones independientes de crítico y estado. Un cadáver delante no bloquea el disparo con atravesamiento.

### Pérdida de acumulaciones de Explosión con multidisparo alto {#blast-overflow}

Si un disparo con mucho multidisparo (como **Boar Prime** con `17+` perdigones en un fotograma) alcanza las **10 acumulaciones de Explosión** antes de procesar todos los impactos, ocurre lo siguiente.
* La 10.ª acumulación detona el área completa de Explosión de `5 m`. **Se descartan todos los estados de Explosión restantes de ese disparo**. Quedan `0` acumulaciones y no empieza una serie nueva.
* **Los arcanos siguen activándose**. Los estados descartados muestran su icono y activan arcanos por estado como **Empoderamiento de Cascadia** (16 estados = 16 instancias de daño fijo, aunque solo 10 contribuyan a la detonación).

### Multidisparo de evoluciones — base, suma y coste de munición {#evo-brackets}

Las ventajas de multidisparo Incarnon intervienen en distintas partes del cálculo.

| Tipo | Fórmula | Ejemplos de evoluciones | Efecto en la configuración |
| --- | --- | --- | --- |
| **Suma fija a la base** | `(B + ΔB) × (1 + MS_mods)` | **Bronco / Bronco Prime** (*Rain of Lead*) | **Todos los mods de multidisparo multiplican la bonificación**, con gran aumento |
| **Suma con los mods** | `B × (1 + MS_mods + ΔMS)` | **Cestra** (*Fortress Salvo*), **Latron** (*Riddled Target*), **Strun** (*Blazing Barrel*) | Se suma a **Cámara Galvanizada** o **Difusión Galvanizada** |
| **Suma fija tras los mods** | `B × (1 + MS_mods) + ΔFlat` | **Torid** (*Final Fusillade* `+3` en el último cartucho), **Furis** (*Stormburst* `+0.4` por acumulación) | Los mods de multidisparo no alteran ni diluyen el bono |
| **Multidisparo con coste de munición** | El daño adicional solo afecta a **los proyectiles extra `M - B`** | **Torid** (*Plentiful Mayhem*), **Braton** (*Munitions Grit*) | Aporta **`0%`** sin mods de multidisparo. Los proyectiles extra gastan munición o cargas adicionales (en rayos aumenta la parte extra `(M - 1)`) |

---

## 7. Mitos frecuentes y realidad {#misconceptions}

> [!MYTH]
> **Myth**: Latron Prime Incarnon supera a Latron Fantasma Incarnon en cualquier configuración.
> **Reality**: En **Latron Prime** Incarnon, cada proyectil extra (`#2+`) usa los valores de **Latron** básico (`80` radial, `32%` de probabilidad crítica, `3.0×` de daño crítico y `24%` de estado, solo el `38.1%` del daño radial con críticos del proyectil `#1`). **Latron Fantasma** conserva sus valores y gana más daño base en la evolución II (`+12` frente a `+6`). Por encima de `M = 1.6`, **Latron Fantasma** supera claramente a **Latron Prime** (`+35.8%` radial por disparo con `M = 3.3`).

> [!MYTH]
> **Myth**: Todas las armas con un archivo `MultiShotProjectileType` tienen proyectiles extra debilitados.
> **Reality**: De las **27 armas de jugador** con `MultiShotProjectileType`, **23** (**Bramma Kuva**, **Laetum**, **Bubonico**, **Bubonico Coda**, **Kompressa Prime**, **Nataruk**, **Shedu**, **Detron Mara**, etc.) solo cambian efectos visuales o sonido y mantienen **estadísticas de combate idénticas al 100%**. Solo difieren **4 armas / 5 formas**, ¡y los proyectiles extra de **Grattler Kuva (Archwing)** son **`+43.4%` más potentes**!

> [!MYTH]
> **Myth**: El fallo del multidisparo de Detron Tenet siempre reduce el daño.
> **Reality**: Los perdigones extra (`#11+`) tienen **`40` de Radiación base** (`+53.8%` frente a los `26` de los originales), pero solo `4%` de probabilidad crítica, `1.5×` de daño crítico y caída a `13–26 m`. A menos de `13 m`, las configuraciones sin crítico de daño bruto o estado superan la progresión lineal en **`+23%`** con el disparo principal. La gran pérdida (`-20.6%`) llega al equipar mods de crítico. La **ráfaga alternativa** evita el fallo por completo.

> [!MYTH]
> **Myth**: El Arsenal calcula correctamente el efecto del multidisparo en las explosiones de Braton / Burston / Zylok Incarnon.
> **Reality**: Las **17 formas de impacto instantáneo con daño de área** producen **exactamente 1 explosión por disparo** (`takes_multishot: false`), sea cual sea el multiplicador que muestre el Arsenal.

> [!MYTH]
> **Myth**: El multidisparo multiplica los estados de Arbucep o la cantidad de orbes de Grimorio.
> **Reality**: **Arbucep** y **Vondar** convierten el multidisparo en un multiplicador exacto de daño `(1 + MS%)` para sus 6 misiles fijos (incluye la base del DoT, `0%` de frecuencia de estado adicional). **Grimorio** siempre lanza **1 orbe** y convierte el multidisparo en **`floor(3 × M)`** objetivos encadenados por pulso.

> [!MYTH]
> **Myth**: Con mucho multidisparo en un arma de objetivo único, los perdigones sobrantes alcanzan automáticamente a los enemigos detrás de la víctima.
> **Reality**: Los perdigones del cartucho viajan juntos. Si el perdigón `#1` mata al objetivo, el cadáver absorbe el resto. Para alcanzar a quienes están detrás necesitas **atravesamiento** (vuelve a tirar el multidisparo por cada cuerpo atravesado) o explosiones de área.

---

## 8. Resumen de consulta rápida {#summary}

| Pregunta | Respuesta |
| --- | --- |
| ¿En qué armas cambian las estadísticas de los proyectiles extra? | Solo **4 armas / 5 formas**. **Latron Prime** Incarnon (más débiles), **Detron Tenet** principal (más base, mucho menos crítico y menor alcance), **Grattler Kuva** en atmósfera (`-2%` de probabilidad crítica y de estado) y Archwing (**`+48.8%` de daño base**), y **Grattler** en Archwing (`-43%`). |
| ¿Por qué **Latron Fantasma** Incarnon supera a **Latron Prime** Incarnon con Cámara Galvanizada? | Los proyectiles `#2+` de Prime vuelven a los valores de **Latron** básico (`80` radial, `32%/3.0×`). Fantasma conserva `100` radial y `48%/3.4×` en cada proyectil. |
| ¿Cómo evito los perdigones con `4%` de probabilidad crítica de **Detron Tenet**? | Usa la **ráfaga alternativa** (`MultiShotProjectileType=""`) o configura el disparo principal para daño bruto sin crítico, estado o **Empoderamiento de Cascadia** a menos de `13 m`. |
| ¿El multidisparo aumenta el DoT de **Arbucep** y **Vondar**? | **Sí**. El multiplicador exacto `(1 + MS%)` entra en la `Base modificada` del impacto directo, la explosión y el DoT, sin azar ni tiradas extra de estado. |
| ¿Por qué **Braton / Burston / Zylok** Incarnon pierden un 35–41% de eficiencia de multidisparo? | La explosión radial de impacto instantáneo usa **`takes_multishot: false`** (siempre 1 explosión por disparo), aunque el Arsenal multiplique el valor. |
| ¿Cómo funciona el multidisparo en **Phantasma / Phage** y en el disparo alternativo de **Grimorio**? | **Phantasma** y **Phage** mantienen fijo el rayo central (`1 + (B - 1) × (1 + MS)`). **Grimorio** conserva 1 orbe y alcanza **`floor(3 × M)`** objetivos por pulso. |
| ¿Son más débiles las copias de multidisparo de **Bramma Kuva**, **Laetum**, **Kompressa Prime** o **Bubonico Coda**? | **No**. En las otras 23 armas con `MultiShotProjectileType` solo cambian los efectos y las estadísticas de combate coinciden al 100%. |
