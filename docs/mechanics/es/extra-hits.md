# Impactos adicionales e IPS oculto

:::infobox
Qué hace | Genera una **instancia secundaria de daño separada** junto a cada impacto no letal, con su propio número y tirada de estado
Escalera de Facción | Impacto de arma **`F¹`** → Impacto adicional **`F²`** → DoT del impacto adicional **`F³`** (**Susurro de Xata desde Explosión** alcanza **`F³`** directo)
Regla base de DoT | Los Impactos adicionales con daño reemplazan la `Base modificada` (**todos los elementos entran a la base del DoT**); los de daño `0` (**Debilitación primaria**) recurren a la base del disparador
Fuentes de paréntesis | **Azote tóxico** → **IPS oculto** del arma (`271` modos) · **Susurro de Xata** → impacto directo del proyectil · **Munición elemental** → copia exacta del impacto
Ranura de Munición elemental | Las **6** fuentes comparten **1 ranura/arma** (`Máxima > Media > Baja`); se suspenden en **Formas Incarnon**
Trampa de crédito de baja | Los Impactos adicionales por script **no llevan proxy de punto débil** — las bajas finales omiten **Cortacabezas Primaria / Precisión Secundaria**, **Mira Galvanizada** y **Evasión**
:::

> [!TLDR] Resumen rápido — 5 reglas que cambian cómo armas tus Impactos adicionales
> * **El daño de Facción se aplica tres veces (`F³`)**: Como el Impacto adicional vuelve a multiplicar por `F` un impacto ya terminado en `F¹` (`F²`) y sustituye la `Base modificada` para su DoT forzado (`F³`), **Rugido + Perdición Prime (`F = 2.55`) multiplica los DoT de Impacto adicional por `16.58×`** — y cada mod elemental de tu arma (incluso Frío o Radiación) pasa a alimentar la base de ese DoT.
> * **Azote tóxico lee paneles físicos ocultos en armas de proyectil**: En **271 modos de arma**, el panel de comportamiento a nivel de arma discrepa de la tarjeta del proyectil. En **Akarius Prime** (tarjeta `100% Impacto`, oculto `10/80/10`), equipar **`+120% Perforación`** aporta `0%` al cohete pero aumenta Azote tóxico en **`+34.3%`**.
> * **Susurro de Xata es el único Impacto adicional que duplica disparos a la cabeza Y se activa con Explosión**: Lee el panel de impacto directo del proyectil (evitando el IPS oculto de Azote tóxico), se activa en cada detonación de **Explosión** de 5 m con **`F³`** restaurando los elementos del arma y tiene tope de 1 efecto de Vacío por impacto.
> * **Las 6 mejoras de Munición elemental compiten por 1 ranura y se detienen en Formas Incarnon**: **Zancada de seda** (`Máxima`) sobrescribe a **Suministro / Runa de Demonium / Sangodae / Gastroparesia** (`Media`), que sobrescriben a **Reconifex** (`Baja`). Ninguna actúa en Formas Incarnon — salvo la **Cadencia de fuego `+30% × Fuerza` de Runa de Demonium**, que sigue activa en ambos casos.
> * **Duplicado cuerpo a cuerpo e Influencia cuerpo a cuerpo leen instantáneas opuestas**: **Duplicado cuerpo a cuerpo** repite la instantánea previa a SC (**`0%` Sobrecarga de condición**, solo críticos amarillos de Nivel 1 exacto); **Influencia cuerpo a cuerpo** difunde el impacto principal posterior a SC a `20 m` (**DoT de base completa a `F³`** incluso en estados forzados de guardia con `0%` de proporción).

## Fórmulas clave {#key-formulas}

| Mecánica | Fórmula / Constante | Alcance y excepciones |
| --- | --- | --- |
| **Impacto adicional de habilidad** | `ImpactoExtra = ImpactoDisparador × Proporción × CorrParéntesis × SegundaParte × F` | `ImpactoDisparador` ya lleva `F¹`, así que el Impacto adicional es **`F²`**; solo **Susurro de Xata** conserva `SegundaParte`, los demás fijan `1×` |
| **Escalera de Facción** | `Impacto arma F¹ → Impacto adicional F² → DoT impacto adicional F³` | `F = 1 + ModFacción + Rugido`; **Susurro de Xata desde Explosión** llega a **`F³`** en el golpe directo de Vacío |
| **Pulso DoT de Impacto adicional** | `Pulso DoT = 0.5 × ImpactoExtra × (1 + ElemCoinc%) × S × F` | Los Impactos adicionales con daño reemplazan `BaseMod`; daño `0` (**Debilitación primaria**) usa `BaseMod` del disparador (aun así `F³`) |
| **Fuente de paréntesis** | `Tarjeta = 1 + ΣE + Σ(w_tarjeta × m_k)` vs `Oculto = 1 + ΣE + Σ(w_oculto × m_k)` | **Munición elemental** copia el impacto (`1`); **Susurro de Xata** lee el impacto directo del proyectil; **Azote tóxico** lee el comportamiento oculto (`271` modos) |
| **Duplicado cuerpo a cuerpo** | Crítico amarillo Nivel 1 repite instantánea pre-SC: **`0% SC`**, golpe `F¹` / DoT `F²` | Tirada fresca de crítico y estado; no puede activar Azote tóxico, Susurro de Xata ni Influencia cuerpo a cuerpo |
| **Influencia cuerpo a cuerpo** | Difusión a `20 m` del golpe pos-SC del huésped: golpe `F₁·F₂` / DoT `F₁·F₂²` (**`F³`** misma facción) | Propaga los 10 estados elementales; estados forzados de `0%` proporción infligen `0` directo pero DoT de base completa |

---

## 1. Leyes unificadas de todo Impacto adicional {#overview}

Las mejoras elementales ordinarias (como **Tropa de choque**) se suman al grupo de mods de tu arma. Un **Impacto adicional** genera una **instancia secundaria de daño separada** junto a cualquier impacto no letal, con su propio número de daño y tirada de estado.

:::diagram extra-hit-ladder

Todos los Impactos adicionales de habilidad obedecen **5 leyes compartidas**:
1. **Activación por instancia**: Cada proyectil de multidisparo, impacto directo, explosión, pulso de rayo, salto de cadena, contacto con Atravesar, rebote, tajo cuerpo a cuerpo y onda de golpe contra el suelo dispara su propio Impacto adicional.
2. **Compuerta de objetivo muerto**: Si el impacto disparador mata al objetivo, el Impacto adicional no se dispara.
3. **Crítico heredado, nunca relanzado**: Los Impactos adicionales de habilidad multiplican el impacto disparador ya terminado (heredando crítico, punto débil y `F¹`) sin volver a tirar crítico ni elevar al cuadrado **Devouring Attrition** (`21×` nunca se convierte en `441×`).
4. **Sin encadenamiento cruzado**: **Azote tóxico**, **Susurro de Xata** y **Munición elemental** nunca se activan entre sí; al acumularse, se ejecutan estrictamente en paralelo desde el impacto principal del arma.
5. **Mitigación real del objetivo**: Cada Impacto adicional se resuelve contra escudos, Sobreguardia (`×1.5` Vacío), armadura y resistencias de salud (Toxina ignora escudos).

### La escalera de triple aplicación de Facción {#faction-ladder}

| Paso de daño | Exponente | Perdición Prime (`+55%`, `F = 1.55`) | Rugido (`+100%`) + Perdición Prime (`F = 2.55`) |
| --- | :---: | :---: | :---: |
| Impacto directo del arma | `F¹` | `1.55×` | `2.55×` |
| DoT ordinario del arma / Detonación de Explosión | `F²` | `2.40×` | `6.50×` |
| **Impacto adicional directo** (y golpe propagado de **Influencia cuerpo a cuerpo**) | **`F²`** | **`2.40×`** | **`6.50×`** |
| **DoT de Impacto adicional** (y **Xata desde Explosión** / **DoT de Influencia**) | **`F³`** | **`3.72×`** | **`16.58×`** |

### Sustitución de la base de estado vs. respaldo de daño 0 {#status-base}

```text
Daño de Impacto adicional = Impacto disparador × Proporción × Corrección de paréntesis × F   (contiene todos los elementos + F²)
Pulso DoT de Impacto add. = 0.5 × Daño de Impacto adicional × (1 + ElemCoinc%) × S × F       (alcanza F³)
```

* **Todos los mods elementales alimentan la base del DoT**: Los mods de Frío o Radiación nunca escalan un efecto ordinario de Toxina, pero con **Azote tóxico**, **Zancada de seda** o **Suministro** de Toxina agrandan el impacto disparador → agrandan el Impacto adicional → agrandan la base del DoT de Toxina.
* **Los elementos coincidentes se aplican dos veces**: `+90% Toxina` escala el Impacto adicional dentro del paréntesis elemental y vuelve a multiplicar el DoT forzado de Toxina por `(1 + 0.90)`.
* **Excepción de daño 0 (**Debilitación primaria**)**: Una división de `0%` de daño no sustituye nada, por lo que su efecto forzado recurre a la **`Base modificada` del impacto disparador** (sin mods elementales), manteniendo **`F³`**.

### Crédito de baja y la división de bajas en punto débil {#weakpoint-kill-split}

Las bajas de remate pertenecen al arma disparadora, **pero las condiciones de baja en punto débil se dividen en dos**:

| Tipo de condición al matar | Ejemplos | ¿Baja a la cabeza de Xata / Munición elemental? | ¿Baja de Azote tóxico? |
| --- | --- | :---: | :---: |
| **Baja estándar de arma** | **Crueldad Primaria**, **Cámara Galvanizada** | **Sí** | **Sí** |
| **Baja con proxy de impacto en punto débil** | **Cortacabezas Primaria / Precisión Secundaria**, **Mira / Punto de mira Galvanizado**, **Evasión** de Cyte-09 | **No** (sin proxy de punto débil) | **No** (torso forzado) |
| **Baja simple en parte cabeza** | **Pax Bolt**, **Perigale**, **Vínculo tenaz**, evoluciones Zariman | **Sí** (copia la parte cabeza) | **No** (torso forzado) |

> [!BUILD]
> Si tu configuración depende de **Cortacabezas Primaria / Precisión Secundaria**, **Mira Galvanizada** o de extender la duración de **Evasión** de Cyte-09, vigila que **Susurro de Xata** o **Suministro** no roben el crédito de baja en punto débil cuando el Impacto adicional remata el último resto de vida.

### Los 11 miembros de Impacto adicional de un vistazo {#members}

| Familia | Miembro | Proporción base (`100%` Fuerza) | Elemento | Estado | Punto débil | Paréntesis / Instantánea | ¿Explosión? | Restricciones clave |
| --- | --- | :---: | :---: | :---: | :---: | --- | :---: | --- |
| **Reconstrucción de comportamiento** | **Azote tóxico** (Saryn 3) | `30%` arma/glaive · `60%` melé | Toxina | **Forzado** | `1×` | **IPS oculto** del arma | No | Melé `2×`, glaives lanzados `1×`; reinicio diferido en disparo secundario |
| **Paquete de arma** | **Susurro de Xata** (Xaku 1) | `26%` | Vacío | `1` tirada (máx. 1) | **`2×`** | **Directo** del proyectil | **Sí (`F³`)** | Dispara en vecinos a 5 m de Explosión; bloquea Attrition `441×` |
| **Munición elemental** | **Zancada de seda** (Oraxia 4) | `40%` / `80%` posado en muro | Toxina | **Forzado** | `1×` | Copia exacta del impacto | No | Prio. **Máx.**; Primarias/Secundarias + baterías; sin Incarnon |
| **Munición elemental** | **Suministro** (Cyte-09 2) | `25%` / `50%` Francotirador | Elegible (10) | **Forzado** | `1×` | Copia exacta del impacto | No | Prio. **Media**; se borra al recargar; sin baterías/Tomos/Incarnon |
| **Munición elemental** | **Runa de Demonium** (Uriel) | `30%` (+`30%` CF) | Calor | **Forzado** | `1×` | Copia exacta del impacto | No | Prio. **Media**; `10 s × Dur.`; **la CF persiste en Incarnon y bajo Oraxia** |
| **Munición elemental** | **Sangodae** (Narin) | `50%` (fijo) | Frío | **Forzado** | `1×` | Copia exacta del impacto | No | Prio. **Media**; `15 s` fijos; admite baterías; sin Incarnon |
| **Munición elemental** | **Gastroparesia** (Grendel) | `15%–75%` (`5×15%`) | Gas | **Forzado** | `1×` | Copia exacta del impacto | No | Prio. **Media**; escala con enemigos en el estómago (máx. 5); sin Incarnon |
| **Munición elemental** | Recarga de **Reconifex** | `25%` (plano) | Calor | **Forzado** | `1×` | Copia exacta del impacto | No | Prio. **Baja** (nunca sobrescribe otras mejoras); se borra al recargar |
| **División daño 0** | **Debilitación primaria** | `0%` | Elem. dividido | **Forzado** | `1×` | `BaseMod` del disparador (`F³`) | No | Arcano primario; se activa con 10 acumulaciones de estado combinado |
| **Melé #1** | **Duplicado cuerpo a cuerpo** | `100%` (crít. Nivel 1) | Igual | Tirada fresca | Heredado | Pre-SC (`0%` SC, `F¹`/`F²`) | No | Admite pesados/glaives/ondas; bloquea Azote/Xata/Influencia |
| **Melé #2** | **Influencia cuerpo a cuerpo** | Prop. elem. | Estado propagado | **Forzado** | `1×` (cabeza `V₁`) | Pos-SC (`F₁·F₂` / `F₁·F₂²`) | No | Propagación `20 m`; estados forzados de `0%` aún hacen DoT completo |

---

## 2. Azote tóxico y paneles físicos ocultos {#hidden-ips}

:::widget extra-hit

### Reglas centrales, cuerpo a cuerpo 2× vs. glaives lanzados 1× {#toxic-lash-rules}

**Azote tóxico** (Saryn 3, `20 / 24 / 26 / 30% × Fuerza`, 100% Toxina forzada, revienta **Esporas**, genera **Nube de contagio**):
1. **Cuerpo a cuerpo `2×` vs. Glaive lanzado `1×`**: Los golpes directos, tajos y golpes contra el suelo reciben **`2×` (`60% × Fuerza`)**; los **vuelos y detonaciones pesadas de glaives lanzados** se resuelven como impactos a distancia (**`1×` / `30% × Fuerza`**).
2. **Torso forzado `1×` y sin activación por estados**: Rechaza todo daño procedente de efectos de estado (**detonaciones de Explosión, arcos de Electricidad y nubes de Gas nunca activan Azote tóxico**).
3. **Siempre lee el comportamiento de impacto activo del arma**: Nunca consulta entidades de proyectil → origina el desajuste de IPS oculto en 271 modos.
4. **Las mejoras posteriores a la fusión se aplican dos veces**: Mejoras incondicionales posfusión (como **Formación de valencia** de Lavos) amplifican tanto el impacto principal como el paréntesis reconstruido de Azote tóxico.
5. **Tope de `+1,596.875%` por canal individual**: Compartido con **Susurro de Xata** — si un único canal modificado supera `15.96875×` (`511/32`), la normalización reduce proporcionalmente todos los canales.

:::example Demostración resuelta: Por qué un 30% de Azote tóxico supera un efecto ordinario de Toxina (+30.2% a 100% Fuerza)
Arma hitscan: `100` Base, `+165%` Base (`2.65×`), `+90%` Frío + `+90%` Toxina (`2.80×`), `+55%` Facción (`F = 1.55`), `100%` Fuerza (`30%` Azote), impacto al cuerpo sin armadura:

| Componente | Cálculo | Impacto / Pulso | Total 6 pulsos | Facción |
| --- | --- | :---: | :---: | :---: |
| Base modificada | `100 × 2.65` | `265.0` | — | — |
| Impacto directo del arma | `265 × 2.80 × 1.55` | **`1,150.1`** | — | `F¹` |
| DoT ordinario de Toxina del arma | `0.5 × 265 × 1.90 × 1.55²` | `604.8` | `3,629.0` | `F²` |
| Impacto adicional de Azote tóxico | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | `F²` |
| **DoT forzado de Toxina de Azote tóxico** | `0.5 × 534.8 × 1.90 × 1.55` | **`787.5`** | **`4,724.9`** | **`F³`** |

Con `200%` de Fuerza (`60%`), cada pulso alcanza `1,575.0` — **`2.6×`** un efecto ordinario de Toxina.
:::

### Por qué discrepan las tarjetas de proyectil y Azote tóxico {#why-mismatch-happens}

* **Armas hitscan y de rayo**: Infligen daño directamente desde el panel de comportamiento de impacto del arma (tarjeta y comportamiento son 100% idénticos).
* **Armas de proyectil** (arcos, lanzadores, virotes, armas de plasma, secundarias arrojadizas, glaives lanzados): Guardan su tarjeta, impacto directo y explosión en una **entidad de proyectil** aparte. El comportamiento de impacto sin usar a nivel de arma conserva una **plantilla por defecto en tercios iguales (`33.3/33.3/33.3`)** o un **reparto heredado de su plantilla padre**.

```text
Paréntesis de tarjeta = 1 + ΣElem% + (w_tarjeta_I × m_I + w_tarjeta_P × m_P + w_tarjeta_C × m_C)
Paréntesis Azote tóxico = 1 + ΣElem% + (w_oculto_I × m_I + w_oculto_P × m_P + w_oculto_C × m_C)
```

Los mods elementales (`ΣElem%`) se comportan con normalidad; **los mods físicos y estadísticas IPS de Agrietados (`m_k`) escalan estrictamente según `w_oculto`**.

:::example Demostración resuelta: Akarius Prime (+120% Perforación aporta 0% al cohete y +34.3% a Azote tóxico)
La tarjeta de **Akarius Prime** es **`100% Impacto`**, pero su comportamiento oculto es **`10% I / 80% P / 10% C`**. Con `100` base, `+180%` elementos (paréntesis `2.80`), `F = 1.0`:

| Mod añadido | Parént. tarjeta | Impacto cohete | Parént. oculto | Azote tóxico (30%) | vs. Base | Suministro (25%) | vs. Base |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Base (`+180%` Elem.) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% Impacto** (**Aporreo**) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% Perforación** (**Perforar**) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% Cortante** (**Mutilar**) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |
:::

### Seis patrones de panel oculto (271 modos con desajuste) {#six-hidden-patterns}

| Patrón oculto | Modos | Reparto oculto (I/P/C) | Armas representativas |
| --- | :---: | :---: | --- |
| **Tercios iguales por defecto** | `182` | `33.3 / 33.3 / 33.3` | **Acceltra Prime**, **Bramma Kuva**, **Zarr Kuva**, **Boltor Prime**, **Laetum** (Incarnon), **Phenmor** (Base), **Ayanga Kuva**, **Larkspur Prime** (Cargado), **Catchmoon**, las 13 cuerpo a cuerpo arrojadizas / glaives |
| **Heredado específico** | `49` | Propio del arma | **Akarius Prime** (`10/80/10`), **Laetum** Base (`10/80/10`), **Felarx** Base (`28/42/30`), **Alternox Prime** (`75/15/10`), **Chakkhurr Kuva** (`37/29/34`), **Tombfinger** (`0/50/50`), **Zymos** (`43/10/47`), **Velocitus** (`40/35/25`) |
| **Impacto puro** | `27` | `100 / 0 / 0` | **Ogris Kuva**, **Epitaph Prime**, **Lanka**, **Latron Prime** (área Incarnon), **Phenmor** (Incarnon), **Angstrum Prisma** (Incarnon), **Miter** (Base), **Bassocyst Coda**, **Nagantaka Prime** (Sec.) |
| **Elemental puro (`0%` IPS)** | `10` | `0 / 0 / 0` | **Astilla Prime**, **Felarx** (Incarnon), **Cedo Prime** (Sec.), **Battacor**, **Corinth** (Sec.), **Afentis** (Base) — los mods físicos aportan `0%` |
| **Cortante puro** | `2` | `0 / 0 / 100` | **Komorex**, **Mandonel** (Base) — los mods de Cortante aplican al `100%` |
| **Perforación pura** | `1` | `0 / 100 / 0` | **Harpak** (Arpón de disparo secundario) |

### Cambios de modo y reinicios diferidos de disparo secundario {#mode-flips}

* **Cambios en Incarnon y disparo secundario**: **Felarx** (`28/42/30` → `0/0/0` Incarnon) · **Laetum** (`10/80/10` → `33/33/33`) · **Phenmor** y **Angstrum Prisma** (`33/33/33` → `100% I`) · **Miter** (`100% I` → `33/33/33`) · **Hystrix Prime** (dardos de Toxina `60/10/30` vs Frío/Calor/Elec. `33/33/33`) · **Alternox Prime** (`75/15/10` → `33/33/33` Sec.) · **Aeolak** (`33/33/33` → `37/29/34` Sec.).
* **Cuerpo a cuerpo arrojadizas (**Glaive Prime**, **Xoris**, **Mazo del Lobo**)**: Los golpes directos usan el IPS de la tarjeta + `2×` Azote; lanzamientos y detonaciones cambian a `33/33/33` + `1×` Azote.
* **Disparos secundarios diferidos (**Plinx Tenet**, **Bubonico / Bubonico Coda**)**: El comportamiento activo vuelve al disparo principal antes de que estalle la granada/vórtice, por lo que Azote tóxico evalúa el panel del disparo principal.
* **Archcañones atmosféricos**: La tabla de armas pesadas sobrescribe los comportamientos base (p. ej. **Ayanga Kuva** pasa de `80% Cortante` a `33/33/33`).

---

## 3. Susurro de Xata: paquete vinculado al arma y Explosión F³ {#xatas-whisper}

### Doble aplicación en punto débil, tope de 1 Vacío y protección de Devouring Attrition {#xata-core}

**Susurro de Xata** (Xaku 1, `20 / 22 / 24 / 26% × Fuerza` de Vacío, a la mitad en espacio Archwing) construye un paquete completo atribuido al arma:
1. **Único Impacto adicional que aplica dos veces puntos débiles y disparos a la cabeza**: En un golpe base de `1,000` con disparo a la cabeza `3×` y `F = 1.55` (impacto `4,650`), Azote tóxico (`30%`, cuerpo `1×`) inflige `2,162.3`, mientras que Susurro de Xata (`26%`, segundo `3×` a la cabeza) inflige **`5,621.9` (`2.60×` más)**.
2. **Una sola comprobación de estado limitada a 1 acumulación de Vacío**: Incluso con `400%` de estado, Susurro de Xata aplica como máximo 1 efecto de Vacío por impacto.
3. **Protección de Devouring Attrition**: Suprime el `21×` no crítico durante Xata para que nunca se eleve al cuadrado a `441×`. El crítico plano (**Vengador Arcano**, Perforación) puede hacer que Xata sea crítico con `1.0×` DC base (ganando daño solo con DC plano como **Vínculo tenaz** `+1.2×` o **Frío**).
4. **Orden de ranuras Helminto**: Xata y Azote tóxico se silencian mutuamente mientras se resuelven en orden de ranura de habilidad (Xata en `Ranura 1/2` antes que Azote en `Ranura 3`; Xata en `Ranura 4` después).

### Rama de impacto directo del proyectil {#xata-projectile-branch}

* **Hitscan, rayos y cuerpo a cuerpo**: Lee el comportamiento de impacto activo del arma (igual que Azote tóxico).
* **Armas de proyectil**: Lee **únicamente el panel de impacto directo del proyectil** — evitando el desajuste de IPS oculto de Azote tóxico en impactos directos, **pero usando también ese panel de impacto directo en explosiones radiales**. Ejemplo: el área Incarnon de **Latron Prime** es `70 Perforación + 70 Calor`, mientras que su impacto directo es `100% Impacto` — por tanto, en la explosión de área, `+120% Impacto` escala Xata a `2.2×` mientras `+120% Perforación` aporta `0%`. Cualquier daño extra plano del arma se reparte en partes iguales entre los canales base positivos.

### Sinergia con detonaciones de Explosión (vecinos en 5 m a F³) {#blast-triple-dip}

Las detonaciones de **Explosión** ya llevan **`F²`** sin mods elementales (`paréntesis = 1`). Como Azote tóxico y Munición elemental rechazan el daño originado por efectos de estado, **Susurro de Xata es el único Impacto adicional activado por detonaciones de Explosión** — añadiendo **`F³`** y **restaurando todo el paréntesis elemental/físico del arma**:
* **Caducidad de acumulación individual a `1.5 s`**: Dispara 1 impacto de Xata por cada acumulación que caduca en el huésped superviviente (`0.30 × Base modificada × F²`).
* **Área de Explosión de `5 m` al llegar a 10 acumulaciones o al morir**: Cada vecino superviviente en `5 m` recibe el golpe agregado de Explosión (`3.0 × Σbases × F²`) y dispara **1 impacto de Xata a `F³` + paréntesis completo del arma**.

:::example Demostración resuelta: Susurro de Xata al 26% desde Explosión de 10 acum. supera a la propia Explosión (+13%)
`265` Base modificada (`100` + `+165%`), `+180%` elementos (`2.80×`), `+55%` Facción (`F = 1.55`), `100%` Fuerza (`26%` Xata):
```text
Área Explosión 10 acum. en vecino a 5 m (F², sin elem.) = 3.0 × 265 × 1.55²            = 1,910.0
Susurro de Xata en ese vecino (F³ + paréntesis 2.80×)   = 1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2
```
Ese único impacto de Vacío del `26%` (`2,155.2`) supera a la Explosión de 10 acumulaciones (`1,910.0`) en un **13%**, es **`4.65×`** mayor que Xata disparado por un impacto directo al cuerpo (`463.5`) y genera una burbuja de Vacío que atrae los disparos siguientes de vuelta al grupo.
:::

---

## 4. La familia de Munición elemental (las 6 fuentes) {#elemental-ammo}

**Zancada de seda** (Oraxia 4), **Suministro** (Cyte-09 2), **Runa de Demonium** (pasiva de Uriel), **Sangodae** (pasiva de Narin), **Gastroparesia** (aumento de Grendel) y la recarga activa de **Reconifex** pasan todos por **un único gestor compartido de Munición elemental** y compiten por **una sola ranura por arma de fuego** (junto con los Decretos de Duviri y la bendición de Frío del `50%` de Pico Yuvan, Hoja Helada de Narin).

### Tubería compartida de copia directa y cuantización en 1/32 {#elemental-ammo-shared}

1. **Copia directamente el impacto conectado (cero desajuste de IPS oculto)**: Suma las fracciones de daño del impacto cuantizadas en pasos de `1/32` (`0.03125`) en los canales físico/elemental/Vacío/Tau (excluyendo Remate/Cinemático). En un arma de tercios iguales (`33.3% × 3`), cada uno cuantiza a `11/32`, sumando `33/32 = 1.03125` — un aumento gratuito del **`+3.125%`**.
2. **Estado forzado al 100% y escalera `F² / F³`**: Incorpora todos los mods elementales del arma a la base del DoT (para el Gas de **Gastroparesia**, todos los elementos del arma entran en la base del Impacto adicional del `75%`, mientras que el pulso exterior de Gas solo lee bonificaciones literales de Gas como **Gas con plomo**).
3. **Punto débil fijo en `1×` y críticos bloqueados**: Ni siquiera las mejoras planas de probabilidad crítica de Warframe pueden hacer que Munición elemental sea crítica.
4. **Solo armas de fuego Primarias/Secundarias en forma base**: Suspendida en **Formas Incarnon** (la forma base sigue siendo elegible); bloquea cuerpo a cuerpo, Archcañones, detonaciones de Explosión e Impactos adicionales por script (Azote tóxico y Xata se ejecutan en paralelo junto a la mejora de Munición elemental ganadora).
5. **Sin proxy de impacto en punto débil**: Las bajas de remate no acumulan **Cortacabezas Primaria / Precisión Secundaria**, **Mira / Punto de mira Galvanizado** ni **Evasión** de Cyte-09.

### Matriz completa de los 6 miembros y pila de prioridad (`Máxima > Media > Baja`) {#elemental-ammo-matrix}

Solo hay **una** mejora de Munición elemental activa por arma de fuego, elegida por nivel (`Máxima > Media > Baja`, y dentro de `Media` gana la proporción resuelta más alta; las mejoras inferiores se reanudan automáticamente cuando expira una de mayor prioridad):

| Propiedad | **Zancada de seda** (Oraxia 4) | **Suministro** (Cyte-09 2) | **Runa de Demonium** (Uriel) | **Sangodae** (Narin) | **Gastroparesia** (Grendel) | Recarga de **Reconifex** |
| --- | --- | --- | --- | --- | --- | --- |
| **Elemento** | **Toxina** | Seleccionable (**10**) | **Calor** (+ Cadencia) | **Frío** | **Gas** | **Calor** |
| **Proporción base** | `40%` (`80%` posado en muro) | `25%` (`50%` Francotiradores / **Neutralizer**) | `30%` (+`30%` CF) | Fijo `50%` | `15%`/enemigo (`75%` con 5) | Plano `25%` |
| **Escala con Fuerza** | **Sí** | **Sí** (captura al lanzar) | **Sí** (`100%` si se subsume) | **No** (`15 s` fijos) | **No** (rango × estómago) | **No** |
| **Compartible en escuadrón** | Propio | **Escuadrón** (2 paquetes) | **Escuadrón** (`10 s × Dur.`) | Propio / runa cliente | Propio | Propio |
| **Baterías y Tomos** | **Sí** | **Excluidos** (**Nataruk**, **Fulmin**, **Shedu**, **Bubonico**, **Cycron**, **Plinx**, **Basmu**, **Rifle de Flujo**, **Pax Charge**, **Grimorio**) | **Sí** | **Sí** | **Sí** | N/A |
| **Formas Incarnon** | **Excluidas** | **Excluidas** | **Excluidas** (**la CF sigue activa**) | **Excluidas** | **Excluidas** | N/A |
| **Se borra al recargar** | No | **Sí** | No | No | No (mientras estómago > 0) | **Sí** |
| **Prioridad de ranura** | **Máxima (`1.ª`)** | Media (`2.ª`) | Media (`2.ª`) | Media (`2.ª`) | Media (`2.ª`) | **Baja (`3.ª`)** |

* **La mejora dividida de Uriel**: El `+30% × Fuerza` de Cadencia de fuego de **Runa de Demonium** es una mejora estándar de Cadencia de fuego independiente (aditiva con mods de CF) — permanece activa incluso en **Formas Incarnon** y aun cuando **Zancada de seda** sobrescriba la ranura de Munición elemental.
* **Suministro y arcos sin batería**: Los arcos sin batería (**Dread**, **Cinta**, **Paris Prime**) y **Epitaph Prime** consumen reserva de munición y **sí** reciben Suministro; **Nataruk** (marcado como batería) y las Kitguns con **Pax Charge** no lo reciben.

### Cartuchos ácidos y cadenas de explosión de cadáveres (`F¹ → F² → F³`) {#acid-shells-extra-hit}

En **Sobek / Sobek Kuva**, **Cartuchos ácidos** detona a los objetivos eliminados por `450 Corrosivo + 45% de Salud Máxima Base del enemigo en Explosión` en un radio de `10 m` (caída lineal, `0%` crítico, `0%` estado). Como la explosión se atribuye al arma:
1. **La explosión escala `F¹`, los Impactos adicionales `F²` y sus DoT `F³`**: Los vecinos supervivientes disparan **Susurro de Xata**, **Azote tóxico** y la **Munición elemental** activa directamente desde el estallido del `45% de Salud Máx.`.
2. **Las bajas directas por Impacto adicional encadenan; las bajas por estado no (Actualización 44.1.3)**: Las bajas causadas por la explosión directa o por el Impacto adicional directo detonan al instante el propio Cartuchos ácidos del vecino; las muertes posteriores por un estado/DoT nacido de un Impacto adicional de Cartuchos ácidos no vuelven a activarlo.

---

## 5. División de estado con daño 0: Debilitación primaria vs. Sobrecarga Secundaria {#primary-debilitate}

Contra objetivos con **10 acumulaciones** de un estado combinado, **Debilitación primaria** genera un **Impacto adicional de `0%` de daño** que fuerza 1 elemento base constituyente al azar (`50/50`, sin consumir las acumulaciones combinadas):

| Combinado con 10 acum. | División base `50/50` |
| --- | :---: |
| **Explosión** / **Radiación** / **Gas** | Calor o Frío · Calor o Electricidad · Calor o Toxina |
| **Magnético** / **Viral** / **Corrosivo** | Frío o Electricidad · Frío o Toxina · Electricidad o Toxina |

* **Respaldo de base con daño 0 + `F³`**: Lee la `Base modificada` del impacto disparador (sin mods elementales) aplicando aun así **`F³`**.
* **Descarta la parte impactada**: Construye un paquete nuevo sin copiar la parte de cabeza/punto débil (**Sobrecarga Secundaria** muta el paquete existente y conserva su parte impactada).
* **Deduplicado por devolución de llamada**: Varios elementos combinados elegibles que sorteen el mismo elemento base en un único impacto aplican como máximo 1 acumulación de ese elemento (si sortean elementos distintos, se aplican todos juntos).

---

## 6. Arcanos cuerpo a cuerpo de Impacto adicional: división de dos instantáneas {#melee-arcanes}

**Duplicado cuerpo a cuerpo** e **Influencia cuerpo a cuerpo** se comportan como polos opuestos porque capturan **dos instantáneas distintas** del golpe:

:::diagram melee-snapshots

### Duplicado cuerpo a cuerpo: repetición de crítico amarillo Nivel 1 y 0% SC {#melee-duplicate}
En Rango 5 (`100%` probabilidad), repite el golpe en **críticos amarillos exactos de Nivel 1**:
1. **Compuerta estricta de Nivel 1 tras todas las mejoras críticas**: Rechaza no críticos y críticos naranjas/rojos (`Nivel ≥ 2`). **Acometida de sangre**, **Avance furioso**, **Vengador Arcano**, **Perforación** (`+5%–+25%`) y las subidas de nivel del conjunto **Vigilante** se resuelven *antes* de la compuerta (de modo que un ascenso Vigilante de amarillo→naranja invalida la duplicación).
2. **Amplia elegibilidad**: Cubre ataques ligeros, ataques pesados, **rebotes y detonaciones pesadas de glaives lanzados**, disparos de sable-pistola, dagas de **Quassus** y ondas de energía cuerpo a cuerpo (**Espada exaltada**, **Viento Desértico**, **Syam**, **Corufell**, **Hate** Incarnon). Las ondas radiales de golpe contra el suelo (`0%` crítico base) requieren mejoras planas de probabilidad crítica.
3. **`0%` Sobrecarga de condición en el Golpe 2**: Repite la instantánea anterior al Paso 1 como un golpe tipificado como DoT — omitiendo **Sobrecarga de condición** pero conservando **Punto de presión**, multiplicadores de guardia/pesado, seguimiento y puntos débiles.
4. **Facción una sola vez (`F¹`/`F²`) y cero activaciones cruzadas**: Tirada fresca de crítico y estado, `+0` de combo, vuelve a activar **Impacto devastador** y **nunca activa Azote tóxico, Susurro de Xata, Influencia cuerpo a cuerpo ni a sí mismo**.

### Influencia cuerpo a cuerpo: instantánea pos-SC, estados de 0% y propagación F³ {#melee-influence}
`20%` de probabilidad en un efecto de Electricidad cuerpo a cuerpo de abrir una ventana de propagación de **`18 s` y `20 m`** (ignora línea de visión; no se refresca mientras está activa):
1. **Propaga los 10 estados elementales** (incluidos los estados elementales forzados de guardia/ataque pesado). Excluye IPS físico, Vacío, Suspendido y todos los estados de Impactos adicionales por script (Azote tóxico, Xata y Munición elemental nunca abren ni propagan a través de Influencia).
2. **Fija una sola vez los multiplicadores de la víctima principal `V₁` (`B₁`)**: La Sobrecarga de condición de `V₁`, el disparo a la cabeza cuerpo a cuerpo (`3×`), el crítico y `F₁` quedan integrados en `B₁`. Los vecinos `V₂` reciben un impacto al torso `1×` sin reevaluar SC ni volver a tirar crítico.
3. **Los estados forzados con `0%` de proporción igualmente propagan DoT de base completa**:
   ```text
   Directo propagado = (B₁ × F₂) × proporción del elemento      (F₁·F₂ = F² misma facción; 0 si proporción es 0%)
   DoT propagado     = captura completa (B₁ × F₂), pulsa × F₂   (ignora proporción; F₁·F₂² = F³ misma facción)
   ```

> [!BUILD]
> Combina **Duplicado cuerpo a cuerpo** con configuraciones de **Punto de presión** / daño base ajustadas cerca del `100%` de probabilidad crítica (evitando pasarse a críticos naranjas y sin mods Vigilante); combina **Influencia cuerpo a cuerpo** con **Sobrecarga de condición** + **Facción** (`F³`) + guardias con estados elementales forzados, ya que incluso los estados forzados de `0%` propagan DoT a potencia completa en `20 m`.

---

## 7. Mitos comunes vs. Realidad {#misconceptions}

> [!MYTH]
> **Myth**: Susurro de Xata y Azote tóxico comparten el mismo desajuste de panel físico oculto en armas de proyectil.
> **Reality**: Solo **Azote tóxico** lee el comportamiento de impacto oculto del arma (`271` modos). **Susurro de Xata** lee el **panel de impacto directo del proyectil** (coincidiendo con impactos directos, aunque también usa el IPS de impacto directo en explosiones radiales como **Latron Prime** Incarnon). **Munición elemental** copia directamente el impacto conectado sin ningún desajuste.

> [!MYTH]
> **Myth**: Los glaives lanzados obtienen el multiplicador cuerpo a cuerpo `2×` de Azote tóxico.
> **Reality**: Los golpes directos, tajos y golpes contra el suelo obtienen `2×` (`60% × Fuerza`); los **vuelos y detonaciones pesadas de glaives lanzados** se resuelven como impactos a distancia (`1×`, `30% × Fuerza`) usando el panel de lanzamiento `33.3/33.3/33.3`.

> [!MYTH]
> **Myth**: Las bajas a la cabeza rematadas por Susurro de Xata o Suministro acumulan Cortacabezas Primaria / Precisión Secundaria, Mira Galvanizada o Evasión de Cyte-09.
> **Reality**: Ambos construyen paquetes por script sin proxy de impacto en punto débil. Las bajas estándar (**Crueldad Primaria**, **Cámara Galvanizada**) y las comprobaciones simples de parte cabeza (**Pax Bolt**, **Perigale**) sí acreditan normalmente, mientras que las bajas en punto débil con proxy (**Cortacabezas Primaria / Precisión Secundaria**, **Mira / Punto de mira Galvanizado**, **Evasión**) no lo hacen.

> [!MYTH]
> **Myth**: Susurro de Xata por encima del 100% de estado aplica múltiples efectos de Vacío o eleva Devouring Attrition al cuadrado a `441×`.
> **Reality**: Xata realiza una sola comprobación de estado limitada a **1 efecto de Vacío por impacto**, y suprime **Devouring Attrition** durante su ejecución para que el `21×` se herede una vez y nunca se eleve al cuadrado.

> [!MYTH]
> **Myth**: Duplicado cuerpo a cuerpo solo funciona en ataques ligeros y copia Sobrecarga de condición en el Golpe 2.
> **Reality**: **Duplicado cuerpo a cuerpo** se activa en cualquier **crítico amarillo exacto de Nivel 1** (incluidos ataques pesados, glaives lanzados, sables-pistola, **Quassus** y ondas de energía), repite la instantánea previa a SC (**`0%` Sobrecarga de condición**, golpe `F¹`) y no puede activar Azote tóxico, Xata ni Influencia.

> [!MYTH]
> **Myth**: Un estado elemental forzado con `0%` de proporción inflige cero DoT al propagarse con Influencia cuerpo a cuerpo.
> **Reality**: Inflige `0` de daño directo propagado a los vecinos en `20 m`, pero el estado propagado captura la base **completa** del impacto principal (SC de `V₁`, punto débil, crítico y **`F³`** en grupos de la misma facción).

> [!MYTH]
> **Myth**: El escalado del paréntesis elemental en Azote tóxico y Susurro de Xata no tiene límite.
> **Reality**: Si cualquier canal de daño modificado supera `15.96875×` (`511/32`) durante la reconstrucción del paréntesis, la normalización lo recorta y reduce proporcionalmente todos los demás canales.

---

## 8. Resumen de referencia rápida {#summary}

| Pregunta | Respuesta |
| --- | --- |
| ¿Cuántas veces se aplica el daño de Facción? | Impacto del arma `F¹` → Impacto adicional `F²` → DoT del Impacto adicional **`F³`** (**Susurro de Xata desde Explosión** pega `F³` directo). |
| ¿Por qué los DoT de Impacto adicional superan a los DoT del arma? | Los Impactos adicionales con daño sustituyen `Base modificada` por el propio Impacto adicional, metiendo todos los mods elementales en la base del DoT más `F³`. |
| ¿Por qué las bajas a la cabeza de Xata / Suministro omiten Cortacabezas / Precisión? | Los Impactos adicionales por script carecen de proxy de impacto en punto débil, por lo que las comprobaciones con proxy (**Cortacabezas Primaria / Precisión Secundaria**, **Mira Galvanizada**, **Evasión**) no las acreditan. |
| ¿En qué se diferencian Azote tóxico, Xata y Munición elemental en proyectiles? | **Azote tóxico** lee el IPS oculto del arma (`271` modos; glaives lanzados `1×`); **Xata** lee el panel directo del proyectil (incluso en área); **Munición elemental** copia directamente el impacto cuantizado conectado. |
| ¿Se acumulan varias mejoras de Munición elemental o funcionan en Forma Incarnon? | **No** — las 6 comparten **1 ranura** (`Zancada de seda` > `Suministro`/`Runa de Demonium`/`Sangodae`/`Gastroparesia` > `Reconifex`) y se detienen en Formas Incarnon (**la Cadencia de fuego de Runa de Demonium** sigue activa en ambos casos). |
| ¿Cómo interactúa Cartuchos ácidos con Impactos adicionales en Sobek? | La explosión escala `F¹` y dispara Impactos adicionales a `F²` (DoT `F³`) sobre vecinos; las bajas directas por Impacto adicional encadenan Cartuchos ácidos, las bajas por estado no (Actualización 44.1.3). |
| ¿Qué Impacto adicional se activa con detonaciones de Explosión? | **Solo Susurro de Xata** — disparándose tanto en caducidades de `1.5 s` como en cada vecino superviviente a `5 m` con `F³` + paréntesis completo del arma restaurado. |
| ¿Por qué Duplicado cuerpo a cuerpo e Influencia cuerpo a cuerpo actúan tan distinto? | **Duplicado** repite la instantánea pre-SC (`0%` SC, `F¹`, solo amarillo Nivel 1, sin activaciones cruzadas); **Influencia** difunde pos-SC a `20 m` (`F²` directo, DoT `F³` de base completa incluso en estados forzados de `0%`). |
