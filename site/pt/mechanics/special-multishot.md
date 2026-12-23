> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/pt/mechanics/special-multishot | Simulator: https://wfsim.app/pt/mechanics/special-multishot#multishot-calculator | Updated: 2026-12-23 | English: https://wfsim.app/mechanics/special-multishot | Reuse: https://wfsim.app/pt/reuse

# Tiro Múltiplo Especial e Projéteis Assimétricos

- **Regra básica**: O Tiro Múltiplo comum adiciona acertos idênticos (`M×`). **6 classes especiais** alteram os atributos de cada projétil, convertem Tiro Múltiplo em dano ou ignoram o bônus
- **Projéteis assimétricos**: **`MultiShotProjectileType`** troca os projéteis `#2+` (ou `#11+` na **[Detron Tenet](https://wfsim.app/weapons/Tenet_Detron)**) por outro tipo em **4 armas / 5 formas**
- **Maior redução de dano**: Na **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnada, os projéteis `#2+` passam de `140` de dano radial (`44%/3.4×`) para os `80` (`32%/3.0×`) da **[Latron](https://wfsim.app/weapons/Latron)** comum. A **[Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith)** mantém os atributos
- **Tiro Múltiplo → dano**: **[Arbucep](https://wfsim.app/weapons/Arbucep)** e **[Vondar](https://wfsim.app/weapons/Vondar)** mantêm o número de projéteis e multiplicam a base do dano direto, em área e de DoT por `M ÷ 6`, sem rolagens extras de status
- **Área sem Tiro Múltiplo**: **17 formas de acerto instantâneo com dano em área** (**[Braton](https://wfsim.app/weapons/Braton)** / **[Burston](https://wfsim.app/weapons/Burston)** / **[Zylok](https://wfsim.app/weapons/Zylok)** Encarnadas, **[Trumna](https://wfsim.app/weapons/Trumna)**, **[Opticor](https://wfsim.app/weapons/Opticor)**) geram **1 explosão por disparo**, qualquer que seja o Tiro Múltiplo
- **Regras em combate**: O Tiro Múltiplo acompanha cada bala. Se o primeiro projétil matar, o corpo absorve os demais. **Penetração** refaz a rolagem por corpo e o status Explosivo descarta acúmulos acima de 10


> [!TLDR] Resumo rápido — 5 regras que explicam o Tiro Múltiplo não uniforme
> * **Os projéteis extras da [Latron Prime](https://wfsim.app/weapons/Latron_Prime) Encarnada usam os atributos da [Latron](https://wfsim.app/weapons/Latron) comum.** O projétil `#1` dispara a onda Prime (`140` de dano radial, `44%` de chance crítica, `3.4×` de multiplicador crítico, `30%` de chance de status). **Todos os projéteis extras (`#2+`) usam a onda comum** (`80` de dano radial, `32%` de chance crítica, `3.0×` de multiplicador crítico, `24%` de chance de status). Com `+200%` de chance crítica e `+120%` de dano crítico, isso rende só **`38.1%`** do dano radial médio do projétil `#1`. A **[Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith)** Encarnada não sofre essa redução e supera a **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** com esses bônus acima de `M = 1.37` no dano total e de `M = 1.58` no radial.
> * **Na [Detron Tenet](https://wfsim.app/weapons/Tenet_Detron), o efeito se inverte conforme os bônus de crítico.** Os 10 projéteis básicos causam `26` de Radiação (`18%` de chance crítica, `2.0×` de multiplicador, queda entre `26–52 m`). Os extras dos mods (`#11+`) usam os valores da **[Detron](https://wfsim.app/weapons/Detron)** comum (`40` de Radiação, `4%` de chance crítica, `1.5×` de multiplicador, queda entre `13–26 m`). Sem bônus de crítico, o disparo primário ganha **`+23%`** de dano bruto além do previsto pela proporção linear. Com `+187%` de chance crítica, `+110%` de dano crítico e `+290%` de Tiro Múltiplo, a diferença é de **`-20.6%`**. **A rajada do carregador no disparo alternativo** mantém `18% / 2.0×` em todos os projéteis.
> * **Na Archwing, a [Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler) ganha mais que o aumento linear (`+48.8%` por projétil extra).** O projétil `#1` causa `50 + 155 = 205` (`27% / 2.1×`) e os projéteis `#2+` causam `100 + 205 = 305` (`25% / 2.0×`). Com **Primed Dual Rounds** (`+110%`), o dano chega a **`2.58×`** em vez de `2.10×`. A **[Grattler](https://wfsim.app/weapons/Grattler)** comum na Archwing sofre o efeito oposto (`535 → 305`, `-43.0%`).
> * **Explosões de acerto instantâneo ignoram o Tiro Múltiplo, apesar do valor no Arsenal.** Nas **17 formas** com esse tipo de explosão, incluindo **[Braton Prime](https://wfsim.app/weapons/Braton_Prime)**, **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)** e **[Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)** Encarnadas, **[Trumna Prime](https://wfsim.app/weapons/Trumna_Prime)** e **[Opticor Vandalizada](https://wfsim.app/weapons/Opticor_Vandal)**, o Arsenal multiplica o dano radial pelo Tiro Múltiplo, mas ocorre **exatamente 1 explosão por disparo**. Com `M = 3.3`, o dano total da **[Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)** Encarnada chega só a **`1.96×`** (perda de `-40.7%`).
> * **[Arbucep](https://wfsim.app/weapons/Arbucep) e [Vondar](https://wfsim.app/weapons/Vondar) convertem Tiro Múltiplo em um multiplicador contínuo de dano, sem rolagens extras de status.** Nenhuma dispara um 7º projétil. A `Base Modificada` dos acertos diretos, explosões e DoTs recebe o fator exato `M ÷ 6`, sem variação aleatória da parte fracionária nem aumento da frequência de status.

## Fórmulas principais

| Classe especial | Fórmula efetiva | Aplicação e exceções |
| --- | --- | --- |
| **`MultiShotProjectileType` assimétrico** | `Shot = B × D_own + (M - B) × D_ms` (`M ≥ B`) | **4 armas / 5 formas** (**[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnada, disparo primário da **[Detron Tenet](https://wfsim.app/weapons/Tenet_Detron)**, **[Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler)** na atmosfera/Archwing, **[Grattler](https://wfsim.app/weapons/Grattler)** na Archwing). Outras **23** usam cópias com os mesmos atributos e efeitos simplificados |
| **Tiro Múltiplo → dano** | `Dmg_per_missile = Base × (M ÷ B)` · `SC = unchanged` | **[Arbucep](https://wfsim.app/weapons/Arbucep)** (`B = 6`), disparos primário e alternativo da **[Vondar](https://wfsim.app/weapons/Vondar)** (`B = 6`). O fator contínuo alcança a base do DoT sem rolagens extras de status |
| **Área de acerto instantâneo (`takes_multishot: false`)** | `Shot = M × D_direct + 1 × D_radial` | **17 formas** (**[Braton](https://wfsim.app/weapons/Braton)/[Burston](https://wfsim.app/weapons/Burston)/[Zylok](https://wfsim.app/weapons/Zylok)** Encarnadas, **[Trumna](https://wfsim.app/weapons/Trumna)**, **[Opticor](https://wfsim.app/weapons/Opticor)**, **[Ambassador](https://wfsim.app/weapons/Ambassador)**, **[Battacor](https://wfsim.app/weapons/Battacor)**) + **5** ataques de arremesso ou disparo alternativo |
| **Feixe central fixo** | `Beams = 1 + (B - 1) × (1 + MS)` | **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (`B = 6`), **[Phage](https://wfsim.app/weapons/Phage)** (`B = 7`). O feixe central fica em `1×` |
| **Orbe único** | `Orbs = 1` · `Bodies_per_pulse = floor(3 × M)` · `Blast = 1×` | O disparo alternativo do **[Grimório](https://wfsim.app/weapons/Grimoire)** sempre lança 1 orbe. Tiro Múltiplo aumenta os alvos por pulso (`100%` do dano a cada salto) |
| **DoT de feixes fundidos** | `Direct × M` · `Status × M` → **`DoT × M²`** (borda da esfera `1×`) | Todos os feixes contínuos (veja [Armas de Feixe](/pt/mechanics/beam-weapons)). **31** esferas terminais ficam em `1×` |

---

## 1. Tiro Múltiplo comum e as 6 classes especiais

Em uma arma comum com Tiro Múltiplo base `B` e valor após os mods `M = B × (1 + MS)`, valem estas regras.
* Cada disparo gera `floor(M)` projéteis garantidos e tem probabilidade de `fract(M)` de gerar mais um. Com `M = 2.3`, saem `2` projéteis em `70%` dos disparos e `3` em `30%`.
* Todos os projéteis têm **dano, chance e multiplicador de crítico, chance de status, queda de dano e explosão radial idênticos**.

Na Evolution Engine, **seis classes fogem da regra uniforme de `M×`**.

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

| Classe | Regra do motor | Acerto direto | Explosão / propagação | Frequência de status | Armas de destaque |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · Projéteis assimétricos** | `MultiShotProjectileType` nos projéteis `> B` | Depende do projétil | Depende do projétil | `SC` de cada tipo | **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** (Encarnada), **[Detron Tenet](https://wfsim.app/weapons/Tenet_Detron)**, **[Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler)**, **[Grattler](https://wfsim.app/weapons/Grattler)** |
| **2 · Tiro Múltiplo → dano** | Fator fixo `M ÷ B` (`B` projéteis) | Linear em `M` (sem sorteio) | Linear em `M` (inclui DoT) | **`1×` fixo** | **[Arbucep](https://wfsim.app/weapons/Arbucep)**, **[Vondar](https://wfsim.app/weapons/Vondar)** |
| **3 · Área sem Tiro Múltiplo** | `takes_multishot: false` no dano radial ou ataque | `M×` | **`1×` fixo por disparo** | Direto `M×`, área `1×` | **[Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok)** Encarnadas, **[Trumna](https://wfsim.app/weapons/Trumna)**, **[Opticor](https://wfsim.app/weapons/Opticor)**, **[Ferrox](https://wfsim.app/weapons/Ferrox)** |
| **4 · Feixe central fixo** | `1 + (B - 1) × (1 + MS)` | Pouco abaixo do linear | — | Proporcional aos feixes (DoT `M²`) | **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, **[Phage](https://wfsim.app/weapons/Phage)** |
| **5 · Orbe único / limite de massas** | `1` orbe ganha saltos / excedente descartado | `1` entidade | `floor(3 × M)` alvos / limite | Por salto / com limite | Disparo alternativo do **[Grimório](https://wfsim.app/weapons/Grimoire)**, **[Stug](https://wfsim.app/weapons/Stug) / Encarnada** |
| **6 · Feixe fundido e esfera** | Fusão no mesmo alvo, `radius_takes_multishot: false` | `M×` (1 rolagem de crítico) | Borda da esfera **`1×`** | DoT **`M²`** no acerto direto | **[Torid](https://wfsim.app/weapons/Torid)** Encarnada, **[Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)**, **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)** Encarnada |

---

## 2. Projéteis assimétricos de Tiro Múltiplo (`MultiShotProjectileType`)

O comportamento de disparo de projéteis do Warframe (`LotusWeaponProjectileFireBehavior`) tem dois campos distintos.
* **`projectileType`** gera os projéteis das `fireIterations` próprias da arma, de `1` a `B`.
* **`MultiShotProjectileType`** gera **todos os projéteis extras dos bônus de Tiro Múltiplo**, de `B + 1` a `N`.

Para que serve esse campo? Em **27 armas de jogador**, cópias simplificadas `...MS` eliminam rastros de partículas pesados e sons em repetição nos projéteis extras. Em **23 delas**, a cópia `...MS` mantém todos os atributos de combate do projétil original. Em **4 armas (5 formas de uso)**, `MultiShotProjectileType` aponta para **outro projétil**, geralmente herdado da arma comum que deu origem à versão Prime ou de Adversário. Assim, os projéteis extras têm **valores completamente diferentes de dano, crítico, status ou queda de dano**.


### Latron Prime e Latron Quimérica nas formas Encarnadas

A maior armadilha do Arsenal está na **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnada.
* A **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnada usa `projectileType = PrimeLatronIncarnonAltFireWaveProj` e `MultiShotProjectileType = LatronIncAltFireWaveMSProj`, a onda da **[Latron](https://wfsim.app/weapons/Latron)** comum.
* A **[Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith)** Encarnada usa `MultiShotProjectileType = ""`. **Todos os projéteis mantêm os atributos da versão Quimérica**. O bônus de dano base da Evolução II também é maior, `+12` contra `+6` da Prime.

| Arma e projétil | Direto (Colisivo) | Radial (Perfurante + Ígneo) | Chance crítica | Mult. crítico | Chance de status | Dano radial médio com críticos (`+200%` de chance / `+120%` de dano) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnada — **Projétil `#1`** | `50` | **`140`** (`70 + 70`) | **`44%`** | **`3.4×`** | **`30%`** | **`1,337.5`** (`100%`) |
| **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnada — **Projéteis `#2+`** | `50` | **`80`** (`40 + 40`, **`-42.9%`**) | **`32%`** | **`3.0×`** | **`24%`** | **`510.1`** (**`38.1%`** de `#1`) |
| **[Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith)** Encarnada — **Todos os projéteis** | `50` | **`100`** (`50 + 50`) | **`48%`** | **`3.4×`** | **`28%`** | **`1,033.1`** (sem redução) |
| **[Latron](https://wfsim.app/weapons/Latron)** Encarnada — **Todos os projéteis** | `50` | `80` (`40 + 40`) | `32%` | `3.0×` | `24%` | `510.1` |

* **Evoluções de bônus fixo afetam os dois tipos.** Com **Riddled Target** (`+6` de dano base na Prime), o projétil `#1` passa a causar `56 + 146` e os projéteis `#2+` passam a causar `56 + 86`. **Critical Parallel** (`+24%` de chance crítica base, `+0.2×` de multiplicador crítico base) eleva `#1` a `68% / 3.6×` e `#2+` a `56% / 3.2×`. A diferença de crítico diminui um pouco, mas o dano radial continua em `140` contra `80`.

#### Comparação entre Latron Prime e Latron Quimérica Encarnadas (+200% de chance crítica, +120% de dano crítico)

Com **Critical Delay** (`+200%` de chance crítica) e **Vital Sense** (`+120%` de dano crítico), sem contar as evoluções de dano base (`+6` na Prime e `+12` na Quimérica) nem a cadência `+10%` maior da Quimérica (`3.67` contra `3.33`).

| Tiro Múltiplo `M` | Radial da **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** | Ganho da Prime frente a `M` | Radial da **[Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith)** | Quimérica vs. Prime (radial) | Quimérica vs. Prime (total por disparo) |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **`1.0`** (sem Tiro Múltiplo / **Primary Acuity**) | **`1,337.5`** | `1.00×` | `1,033.1` | `-22.8%` | `-14.6%` |
| **`1.9`** (**Split Chamber** `+90%`) | `1,796.6` | `1.34×` (`-29.3%` de perda) | **`1,962.9`** | **`+9.3%`** | **`+15.0%`** |
| **`3.3`** (**Galvanized Chamber** no máximo) | `2,510.7` | **`1.88×`** (`-43.1%` de perda) | **`3,409.3`** | **`+35.8%`** | **`+37.4%`** |

* **Ponto de virada por disparo** — a **[Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith)** supera a **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** em **`M = 1.37`** no total e **`M = 1.58`** no radial, antes mesmo de aproveitar todo o bônus de **Split Chamber**. A cadência (`3.67` contra `3.33`) e o dano da Evolução II (`+12` contra `+6`) ampliam a diferença de DPS sustentado.


### Detron Tenet — disparo primário e rajada do carregador

Na **[Detron Tenet](https://wfsim.app/weapons/Tenet_Detron)**, os bônus de crítico podem **inverter o efeito** do Tiro Múltiplo.
* O **disparo primário** (`fireIterations = 10`) usa `MultiShotProjectileType = .../CorpusHandShotgun/CannonProjectileMS` da **[Detron](https://wfsim.app/weapons/Detron)** comum. Os projéteis **`#1–#10`** usam os atributos da **[Detron Tenet](https://wfsim.app/weapons/Tenet_Detron)** e os **`#11+`**, os da **[Detron](https://wfsim.app/weapons/Detron)** comum. **A Radiação base é maior (`40` contra `26`, `+53.8%`), mas o crítico cai muito (`4% / 1.5×` contra `18% / 2.0×`) e as distâncias de queda de dano caem pela metade (`13–26 m` contra `26–52 m`).**
* A **rajada do carregador no disparo alternativo** usa `MultiShotProjectileType = ""`. **Todos os projéteis mantêm `26` de Radiação, `18%` de chance crítica, `2.0×` de multiplicador crítico, `10%` de chance de status e queda de dano entre `26–52 m`**.
* O bônus de Valência do progenitor e os mods afetam os dois tipos normalmente. Com `+50%` de dano Ígneo do progenitor, a base dos projéteis `#1–#10` passa a `39` e a dos `#11+` passa a `60`.

| Modo e projéteis | Radiação base | Chance crítica | Mult. crítico | Status | Queda de dano (mín.) | Média por projétil sem mods | Média com crítico (`+187%` de chance / `+110%` de dano) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Primário — Projéteis `#1–#10`** (e toda a **rajada do carregador**) | `26` | **`18%`** | **`2.0×`** | `10%` | `26–52 m` (`18`) | `30.68` | **`68.98`** |
| **Primário — Projéteis `#11+`** (Tiro Múltiplo) | **`40`** (`+53.8%`) | **`4%`** (`-78%`) | **`1.5×`** | `9%` | **`13–26 m`** (`14`) | **`40.80`** (`+33.0%`) | **`49.87`** (`-27.7%`) |

#### Detron Tenet sem e com bônus de crítico (+230% e +290% de Tiro Múltiplo)

* **Sem bônus de crítico** (`0%` de chance crítica adicional / `0%` de dano crítico adicional)
  * Com `+230%` de Tiro Múltiplo (`33` projéteis = `10` originais + `23` extras), a média do disparo primário é `10 × 30.68 + 23 × 40.80 =` **`1,245.2`** (`4.06×` do valor base, **`+23.0%` acima** dos `1,012.4` por bala da rajada do carregador).
* **Com bônus de crítico** (**Primed Pistol Gambit** `+187%` + **Primed Target Cracker** `+110%`)
  * Com `+290%` de Tiro Múltiplo (**Galvanized Diffusion** `+230%` + **Lethal Torrent** `+60%` = `39` projéteis), **`29` dos `39` projéteis (`74.4%`) ficam com `4%` de chance crítica e `1.5×` de multiplicador**. A média do disparo primário é `10 × 68.98 + 29 × 49.87 =` **`2,136.1`** (`3.10×`), contra `2,690.3` (`3.90×`) da rajada do carregador, uma diferença de **`-20.6%` por bala**. Após `13 m` a perda aumenta, pois a queda de dano ocorre entre `13–26 m`.


### Grattler Kuva e Grattler na atmosfera e na Archwing

As duas Arquearmas da família [Grattler](https://wfsim.app/weapons/Grattler) herdam um projétil de Tiro Múltiplo da Archwing (`GrattlerWavProjSpaceMS`, `100` de dano direto + `205` de Explosivo, `25%` de chance crítica, `2.0×` de multiplicador e `25%` de chance de status), com **efeitos opostos**.

| Variante e uso | Projétil `#1` (direto + Explosivo) | Crítico / status de `#1` | Projéteis `#2+` (direto + Explosivo) | Crítico / status de `#2+` | Razão (`#2+ ÷ #1`) | **Primed Dual Rounds** (`+110%`, `M = 2.1`) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler)** (Atmosfera) | `140 + 235 = 375` | `27% / 2.0× / 27%` | `140 + 235 = 375` | **`25% / 2.0× / 25%`** | `0.984×` (`-1.6%`) | `2.08×` (quase linear) |
| **[Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler)** (Archwing) | `50 + 155 = 205` | `27% / 2.1× / 27%` | **`100 + 205 = 305`** (`+48.8%`) | `25% / 2.0× / 25%` | **`1.434×`** (**acima do linear**) | **`2.58×`** (`+22.7%` de bônus) |
| **[Grattler](https://wfsim.app/weapons/Grattler)** (Archwing) | `225 + 310 = 535` | `25% / 2.0× / 25%` | **`100 + 205 = 305`** (`-43.0%`) | `25% / 2.0× / 25%` | **`0.570×`** (`-43.0%` de perda) | **`1.63×`** (`-22.5%` de perda) |
| **[Grattler](https://wfsim.app/weapons/Grattler)** (Atmosfera) | `225 + 310 = 535` | `25% / 2.0× / 25%` | *Sem troca* | *Idênticos* | `1.000×` | `2.10×` (exato) |

* Na **Archwing**, o projétil original da **[Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler)** causa apenas `50 + 155`, mas `MultiShotProjectileType` ainda aponta para `GrattlerWavProjSpaceMS` (`100 + 205`). Assim, **cada projétil extra é `+43.4%` mais forte**.

### 23 armas com `MultiShotProjectileType` que só altera os efeitos

A análise completa do banco de armas do cliente confirmou que **outras 23 armas de jogador** usam `MultiShotProjectileType` apenas para remover rastros e sons. **Dano, crítico, status e queda de dano são 100% idênticos**.
* **Primárias (15)**: **[Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma)**, **[Drakgoon](https://wfsim.app/weapons/Drakgoon)**, **[Cernos Mutalista](https://wfsim.app/weapons/Mutalist_Cernos)**, **[Bubônico](https://wfsim.app/weapons/Bubonico)**, **[Bubônico Coda](https://wfsim.app/weapons/Coda_Bubonico)**, **[Paracyst](https://wfsim.app/weapons/Paracyst)**, **[Basmu](https://wfsim.app/weapons/Basmu)**, **[Shedu](https://wfsim.app/weapons/Shedu)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)** (carregada), **[Alternox](https://wfsim.app/weapons/Alternox)**, **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)**, **[Panthera Prime](https://wfsim.app/weapons/Panthera_Prime)**, **[Phantasma](https://wfsim.app/weapons/Phantasma)** (alternativo), **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (alternativo), **[Latron](https://wfsim.app/weapons/Latron)** (Encarnada).
* **Secundárias (8)**: **[Detron](https://wfsim.app/weapons/Detron)**, **[Detron Mara](https://wfsim.app/weapons/Mara_Detron)**, **[Kulstar](https://wfsim.app/weapons/Kulstar)**, **[Hystrix](https://wfsim.app/weapons/Hystrix)** (todos os 4 espinhos), **[Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime)** (todos os 4 espinhos), **[Kompressa](https://wfsim.app/weapons/Kompressa)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**, **[Laetum](https://wfsim.app/weapons/Laetum)** (Encarnada).

As armas dessa lista **não sofrem nenhuma penalidade oculta** nos projéteis extras.

---

## 3. Conversão de Tiro Múltiplo em dano (`Arbucep` e `Vondar`)

**[Arbucep](https://wfsim.app/weapons/Arbucep)** (`B = 6`, seis mísseis de elementos fixos, um de cada tipo Explosivo, Corrosivo, Gasoso, Magnético, Radiação e Viral) e **[Vondar](https://wfsim.app/weapons/Vondar)** (`B = 6`, tanto na onda de escopeta primária quanto na salva alternativa de mísseis teleguiados) usam `multishot_adds_damage: true`.

```text
Projéteis disparados = B (sempre 6, nunca 7 ou mais)
Fator de dano por projétil = M ÷ B = 1 + MS%   (fator contínuo exato, sem sorteio)
Base Modificada de acertos diretos, explosões e DoT × (1 + MS%)
Chance de status por míssil = inalterada (1×, sem multiplicar por M)
```

1. **Sem sorteio da parte fracionária** — com `+110%` de Tiro Múltiplo (`M = 12.6`), uma arma comum de 6 projéteis dispara `12` (`40%`) ou `13` (`60%`). A **[Arbucep](https://wfsim.app/weapons/Arbucep)** dispara `6` mísseis com multiplicador exato de **`2.10×`** cada.
2. **O fator entra na base do DoT (`Base Modificada`)** — em testes com a **[Arbucep](https://wfsim.app/weapons/Arbucep)** (`+110%` de Tiro Múltiplo, vulnerabilidade a Gasoso `×1.5`), a explosão do míssil de gás passou de `228 × 1.5 = 342` para `228 × 2.1 × 1.5 =` **`718`**. Cada tique de DoT Gasoso chegou a `0.5 × (228 × 2.1 + 1) × 1.5 =` **`360`**, confirmando o fator integral de `2.1×` na base do DoT.
3. **Sem rolagens extras de status nem ativações adicionais por acerto** — em armas de feixe, o tique fundido multiplica o dano base e a chance de status, gerando DoTs em `M²`. A chance de status por míssil fica fixa na **[Arbucep](https://wfsim.app/weapons/Arbucep)** (`34.9%`) e na **[Vondar](https://wfsim.app/weapons/Vondar)** (`11%`). O Tiro Múltiplo aumenta o dano direto e o DoT **linearmente (`1 + MS%`)**, sem acelerar os acúmulos de status ou a carga por acerto, como a do disparo alternativo da **[Vondar](https://wfsim.app/weapons/Vondar)**, que exige 18 acertos.

---

## 4. Explosões e ataques que ignoram Tiro Múltiplo (`takes_multishot: false`)

### Dano em área de acerto instantâneo — 1 explosão por disparo

Nas **17 formas de acerto instantâneo em área de armas de fogo**, o raio direto acompanha o Tiro Múltiplo (`M×`), mas **a explosão radial ocorre uma única vez por disparo (`1×`)**. A dica do Arsenal multiplica incorretamente o dano radial por `M`.

```text
Dano médio real por disparo = M × D_direct + 1 × D_radial
Eficiência do Tiro Múltiplo = (M × D_direct + D_radial) ÷ (M × (D_direct + D_radial))
```

| Família (17 formas) | Base direta | Base radial (`1×` por disparo) | Raio | Valor nominal com `M = 3.3` | **Ganho real com `M = 3.3`** | Perda de eficiência |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)** (Encarnada) · **[Zylok](https://wfsim.app/weapons/Zylok)** (Encarnada) | `500` · `400` | **`700`** · **`600`** | `6.0 m` | `3.30×` | **`1.96×`** · **`1.92×`** | **`-40.7%`** · **`-41.8%`** |
| **[Braton](https://wfsim.app/weapons/Braton)** / **[Braton-MK1](https://wfsim.app/weapons/MK1-Braton)** / **[Braton Prime](https://wfsim.app/weapons/Braton_Prime)** / **[Braton Vandalizada](https://wfsim.app/weapons/Braton_Vandal)** (Encarnada) | `50`–`70` | **`50`–`70`** (`50%` do total) | `3.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[Burston](https://wfsim.app/weapons/Burston)** / **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)** (Encarnada) | `3` · `13` | **`3` · `13`** (`50%` do total) | `2.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[Battacor](https://wfsim.app/weapons/Battacor)** (carregado) | `624` | **`624`** (`50%` do total) | `3.4 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[Ambassador](https://wfsim.app/weapons/Ambassador)** (carregado) | `600` | **`800`** (`57%` do total) | `6.0 m` | `3.30×` | **`1.99×`** | **`-39.8%`** |
| **[Trumna](https://wfsim.app/weapons/Trumna)** / **[Trumna Prime](https://wfsim.app/weapons/Trumna_Prime)** (primário) | `82` · `85` | **`50`** | `1.6 m` | `3.30×` | **`2.43×`–`2.45×`** | **`-25.8%`** |
| **[Opticor](https://wfsim.app/weapons/Opticor)** / **[Opticor Vandalizada](https://wfsim.app/weapons/Opticor_Vandal)** (carregado e rápido) | `1000` · `400` | **`400` · `200`** | `6.0` / `4.6 m` | `3.30×` | **`2.64×` · `2.53×`** | **`-20.0%`–`-23.2%`** |

* **Medição em jogo** — na **[Braton Prime](https://wfsim.app/weapons/Braton_Prime)** Encarnada com `M = 2.5`, a rajada mínima de duas balas gera cerca de `5` acertos diretos e **exatamente `2` explosões**, 1 por disparo, nunca 1 por projétil.

### Arremessos, ataques especiais e esferas de feixe sem bônus de Tiro Múltiplo

1. **5 ataques inteiros com `takes_multishot: false`** — os arremessos de **[Ferrox](https://wfsim.app/weapons/Ferrox)**, **[Ferrox Tenet](https://wfsim.app/weapons/Tenet_Ferrox)**, **[Scourge](https://wfsim.app/weapons/Scourge)** e **[Scourge Prime](https://wfsim.app/weapons/Scourge_Prime)** e o disparo alternativo de **[Enkaus](https://wfsim.app/weapons/Enkaus)** ignoram totalmente o Tiro Múltiplo. Os mods acrescentam `0%` de dano ao arremesso da lança ou ao ataque alternativo.
2. **31 esferas terminais de feixe (`radius_takes_multishot: false`)** — em feixes contínuos com área terminal, como **[Torid](https://wfsim.app/weapons/Torid)** Encarnada (esfera de `2.3 m`), **[Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)**, **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)** Encarnada, **[Glaxion Vandalizada](https://wfsim.app/weapons/Glaxion_Vandal)**, **[Gaze](https://wfsim.app/weapons/gaze_primary)** (primária) e **[Catabolista](https://wfsim.app/weapons/Catabolyst)**, só o alvo direto recebe o Tiro Múltiplo fundido `M`. Os inimigos atingidos apenas pela borda da esfera e as cadeias que partem deles ficam em **`1×`**. Veja as regras completas em [Armas de Feixe](/pt/mechanics/beam-weapons).

---

## 5. Ganhos não proporcionais — feixe central, orbe único e limite de massas

### Feixe central fixo (`Phantasma` e `Phage`)

Nas escopetas de vários feixes, **1 feixe central** fica fixo. O Tiro Múltiplo multiplica apenas o anel externo.

```text
Feixes efetivos = 1 + (B - 1) × (1 + MS%)
```

| Arma | Base `B` (externos + central) | `+120%` de Tiro Múltiplo (`2.2×`) | Previsão linear | `+230%` de Tiro Múltiplo (`3.3×`) | Previsão linear |
| --- | :---: | :---: | :---: | :---: | :---: |
| **[Phantasma](https://wfsim.app/weapons/Phantasma)** / **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** | `6` (`5 + 1`) | **`12.0`** (`2.00×`) | `13.2` (`-9.1%`) | **`17.5`** (`2.92×`) | `19.8` (`-11.6%`) |
| **[Phage](https://wfsim.app/weapons/Phage)** | `7` (`6 + 1`) | **`14.2`** (`2.03×`) | `15.4` (`-7.8%`) | **`20.8`** (`2.97×`) | `23.1` (`-10.0%`) |

O feixe central fixo reduz o número efetivo de feixes em `8–12%` em relação à previsão simples `B × (1 + MS)`. Os feixes contínuos ainda se fundem em 1 tique, sejam `12.0` ou `17.5` feixes, e o DoT continua proporcional a `M²`.

### Tiro Múltiplo convertido em saltos de um orbe (disparo alternativo do `Grimório`)

O disparo alternativo do **[Grimório](https://wfsim.app/weapons/Grimoire)** sempre lança **1 único orbe**, nunca 2 ou mais. Após `6 s`, ocorre **1 explosão fixa de `200` de dano Elétrico (`takes_multishot: false`)**. O Tiro Múltiplo aumenta o número de inimigos atingidos por pulso a cada `1 s`, incluindo o alvo inicial do orbe, com `100%` de dano por salto, sem redução.

```text
Alvos atingidos por pulso = floor(3 × M)
```

| Tiro Múltiplo `M` | `1.0` | `1.6` | `2.1` | `2.7` | `3.6` | `3.9` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Alvos por pulso (medição em jogo)** | **`3`** | **`4`** | **`6`** | **`8`** | **`10`** | **`11`** |

* Contra **um único alvo**, o Tiro Múltiplo acrescenta `0%` ao dano do orbe alternativo do **[Grimório](https://wfsim.app/weapons/Grimoire)**, pois cada pulso atinge esse 1 inimigo uma vez. Em **grupos**, cada `+1.0` de Tiro Múltiplo acrescenta `3` acertos por segundo, cada um com `280` de dano Elétrico integral e status Elétrico garantido. Isso multiplica diretamente a geração de acúmulos dos mods de Invocação do Tomo.

### Excesso de acúmulos e espera pela explosão (`Stug` e `Stug` Encarnada)

Na **[Stug](https://wfsim.app/weapons/Stug)** (limite de `10` acúmulos) e na **[Stug](https://wfsim.app/weapons/Stug)** Encarnada (limite de `5`), os projéteis se fundem em uma única massa aderente no impacto. Se um disparo já exceder o limite (`M > 10` na comum ou `M > 5` na Encarnada), **o excedente é descartado sem detonação imediata**. Mesmo formada no limite, a massa espera os `1.5 s` completos do pavio para explodir.

---

## 6. Regras de resolução em combate

### Tiro Múltiplo por bala — bloqueio por corpos e Penetração

Testes em jogo mostram como o Tiro Múltiplo interage com a morte do alvo, as rajadas e a **Penetração**.
1. **O corpo absorve os demais projéteis da bala.** Os acertos de Tiro Múltiplo de uma bala seguem a mesma trajetória e são processados em sequência. Se o projétil `#1` matar o inimigo, o corpo absorve os projéteis `#2..N` daquela bala e protege quem está atrás. A explosão radial do projétil `#1` ainda atinge os inimigos vivos ao redor.
2. **Para o bloqueio por corpos, a rajada conta como um disparo.** Uma rajada de 3 balas da **[Burston](https://wfsim.app/weapons/Burston)** contra o inimigo da frente com 1 de Vida gasta 3 balas e mata só esse inimigo, a menos que haja **Penetração**.
3. **A Penetração refaz a rolagem de Tiro Múltiplo a cada corpo atravessado.** Se uma bala atravessar o inimigo A e atingir B, o jogo sorteia novamente os projéteis para B, com testes independentes de crítico e status. Um corpo à frente não bloqueia a bala perfurante.

### Descarte de acúmulos de Explosivo com Tiro Múltiplo alto

Quando um disparo com Tiro Múltiplo alto, como o da **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)** com `17+` projéteis em um quadro, completa **10 acúmulos de Explosivo** antes de terminar, aplicam-se duas regras.
* O 10º acúmulo detona a área completa de `5 m` e **todos os efeitos de Explosivo restantes do mesmo disparo são descartados**. Sobram `0` acúmulos, sem iniciar outra sequência.
* **Os Arcanos continuam sendo ativados.** Os efeitos descartados ainda exibem o ícone e ativam Arcanos como **Empoderamento da Cascada** a cada ocorrência. São 16 instâncias de dano fixo para 16 efeitos, mesmo que só 10 contribuam para a detonação.

### Etapas do cálculo de Tiro Múltiplo nas evoluções — base, soma e custo de munição

Os bônus de Tiro Múltiplo das evoluções Encarnadas entram em etapas diferentes do cálculo.

| Tipo | Fórmula | Evoluções de exemplo | Como o bônus escala |
| --- | --- | --- | --- |
| **Aumento fixo da base** | `(B + ΔB) × (1 + MS_mods)` | **[Bronco](https://wfsim.app/weapons/Bronco) / [Bronco Prime](https://wfsim.app/weapons/Bronco_Prime)** (*Rain of Lead*) | Todos os mods de Tiro Múltiplo multiplicam o bônus |
| **[Soma](https://wfsim.app/weapons/Soma) com os mods** | `B × (1 + MS_mods + ΔMS)` | **[Cestra](https://wfsim.app/weapons/Cestra)** (*Fortress Salvo*), **[Latron](https://wfsim.app/weapons/Latron)** (*Riddled Target*), **[Strun](https://wfsim.app/weapons/Strun)** (*Blazing Barrel*) | [Soma](https://wfsim.app/weapons/Soma)-se diretamente aos bônus dos mods de Tiro Múltiplo |
| **[Soma](https://wfsim.app/weapons/Soma) fixa após os mods** | `B × (1 + MS_mods) + ΔFlat` | **[Torid](https://wfsim.app/weapons/Torid)** (*Final Fusillade* `+3` na última bala), **[Furis](https://wfsim.app/weapons/Furis)** (*Stormburst* `+0.4` por acúmulo) | Entra após os mods de Tiro Múltiplo, sem amplificação nem diluição pelos mods |
| **Tiro Múltiplo com custo de munição** | O bônus de dano afeta **apenas os projéteis extras `M - B`** | **[Torid](https://wfsim.app/weapons/Torid)** (*Plentiful Mayhem*), **[Braton](https://wfsim.app/weapons/Braton)** (*Munitions Grit*) | Contribui com `0%` quando `M = B`. Projéteis extras consomem mais munição ou cargas. Em feixes, só a parcela `(M - 1)` recebe o bônus |

---

## 7. Mitos e realidade

> [!MYTH]
> **Myth**: A [Latron Prime](https://wfsim.app/weapons/Latron_Prime) Encarnada sempre causa mais dano que a [Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith) Encarnada, independentemente do Tiro Múltiplo.
> **Reality**: Na **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnada, todos os projéteis extras (`#2+`) usam a **[Latron](https://wfsim.app/weapons/Latron)** comum (`80` de dano radial, `32%` de chance crítica, `3.0×` de multiplicador, `24%` de chance de status). Com `+200%` de chance crítica e `+120%` de dano crítico, rendem só `38.1%` do dano radial do projétil `#1`. A **[Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith)** mantém os atributos e ganha mais dano base na Evolução II (`+12` contra `+6`). Acima de `M = 1.6`, a **[Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith)** supera a **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** (`+35.8%` de dano radial por disparo com `M = 3.3`).

> [!MYTH]
> **Myth**: Toda arma com `MultiShotProjectileType` tem projéteis extras enfraquecidos.
> **Reality**: Das **27 armas de jogador** com `MultiShotProjectileType`, **23** (**[Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma)**, **[Laetum](https://wfsim.app/weapons/Laetum)**, **[Bubônico](https://wfsim.app/weapons/Bubonico)**, **[Bubônico Coda](https://wfsim.app/weapons/Coda_Bubonico)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)**, **[Shedu](https://wfsim.app/weapons/Shedu)**, **[Detron Mara](https://wfsim.app/weapons/Mara_Detron)** etc.) usam cópias que só alteram imagem e som, com **atributos de combate 100% idênticos**. Só **4 armas / 5 formas** têm diferenças, e os projéteis extras da **[Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler) (Archwing)** são **`+43.4%` mais fortes**.

> [!MYTH]
> **Myth**: O bug de Tiro Múltiplo da [Detron Tenet](https://wfsim.app/weapons/Tenet_Detron) sempre reduz o dano.
> **Reality**: Os projéteis extras (`#11+`) têm **`40` de Radiação base** (`+53.8%` sobre os `26` originais), mas só `4%` de chance crítica, `1.5×` de multiplicador e queda de dano entre `13–26 m`. Em até `13 m`, sem bônus de crítico, o disparo primário causa **`+23%`** de dano além da previsão linear. Com `+187%` de chance crítica e `+110%` de dano crítico, a diferença é de **`-20.6%`** em relação à **rajada do carregador**, que não troca os projéteis.

> [!MYTH]
> **Myth**: O Arsenal mostra o efeito correto do Tiro Múltiplo no dano das explosões de [Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok) Encarnadas.
> **Reality**: Todas as **17 formas de acerto instantâneo em área** geram **exatamente 1 explosão por disparo** (`takes_multishot: false`), independentemente do multiplicador exibido no Arsenal.

> [!MYTH]
> **Myth**: Tiro Múltiplo multiplica os efeitos de status da [Arbucep](https://wfsim.app/weapons/Arbucep) ou a quantidade de orbes do [Grimório](https://wfsim.app/weapons/Grimoire).
> **Reality**: **[Arbucep](https://wfsim.app/weapons/Arbucep)** e **[Vondar](https://wfsim.app/weapons/Vondar)** aplicam o multiplicador exato de dano `(1 + MS%)` aos 6 mísseis fixos, inclusive na base do DoT, com `0%` de aumento na frequência de status. O **[Grimório](https://wfsim.app/weapons/Grimoire)** sempre lança **1 orbe** e converte Tiro Múltiplo em **`floor(3 × M)`** alvos encadeados por pulso.

> [!MYTH]
> **Myth**: Com Tiro Múltiplo alto em uma arma de alvo único, os projéteis restantes atingem automaticamente os inimigos atrás do alvo abatido.
> **Reality**: O Tiro Múltiplo acompanha a bala. Se o projétil `#1` matar o alvo, o corpo absorve os demais projéteis daquela bala. Para atingir quem está atrás, é preciso **Penetração**, que refaz a rolagem a cada corpo, ou explosões em área.

---

## 8. Resumo para consulta rápida

| Pergunta | Resposta |
| --- | --- |
| Quais armas mudam os atributos dos projéteis extras? | Apenas **4 armas / 5 formas**. **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnada (mais fraca), **[Detron Tenet](https://wfsim.app/weapons/Tenet_Detron)** primária (base maior, crítico bem menor, queda mais cedo), **[Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler)** na atmosfera (`-2%` de chance crítica e de status) e na Archwing (**`+48.8%` de dano base**), além da **[Grattler](https://wfsim.app/weapons/Grattler)** na Archwing (`-43%`). |
| Por que a **[Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith)** Encarnada supera a **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnada com Galvanized Chamber? | Os projéteis `#2+` da Prime usam a **[Latron](https://wfsim.app/weapons/Latron)** comum (`80` de dano radial, `32%/3.0×`). A Quimérica mantém `100` de dano radial e `48%/3.4×` em todos. |
| Como a **rajada do carregador** da **[Detron Tenet](https://wfsim.app/weapons/Tenet_Detron)** difere do disparo primário? | Na **rajada do carregador**, `MultiShotProjectileType=""`, então `100%` dos projéteis mantêm `26` de Radiação, `18%` de chance crítica, multiplicador de `2.0×` e queda de dano entre `26–52 m`. No disparo primário, os projéteis `#11+` passam a ter `40` de Radiação, `4%` de chance crítica, multiplicador de `1.5×` e queda entre `13–26 m`. |
| Tiro Múltiplo aumenta o DoT de **[Arbucep](https://wfsim.app/weapons/Arbucep)** e **[Vondar](https://wfsim.app/weapons/Vondar)**? | **Sim.** O fator exato `(1 + MS%)` entra na `Base Modificada` dos acertos diretos, explosões e DoTs, sem variação aleatória ou rolagens extras de status. |
| Por que **[Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok)** Encarnadas perdem 35–41% de eficiência de Tiro Múltiplo? | A explosão de acerto instantâneo usa **`takes_multishot: false`** e ocorre só 1 vez por disparo, apesar da multiplicação exibida no Arsenal. |
| Como o Tiro Múltiplo funciona em **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phage](https://wfsim.app/weapons/Phage)** e no disparo alternativo do **[Grimório](https://wfsim.app/weapons/Grimoire)**? | **[Phantasma](https://wfsim.app/weapons/Phantasma)** / **[Phage](https://wfsim.app/weapons/Phage)** mantêm o feixe central fixo (`1 + (B - 1) × (1 + MS)`). O **[Grimório](https://wfsim.app/weapons/Grimoire)** mantém 1 orbe e atinge **`floor(3 × M)`** alvos por pulso. |
| Os projéteis extras de **[Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma)**, **[Laetum](https://wfsim.app/weapons/Laetum)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)** ou **[Bubônico Coda](https://wfsim.app/weapons/Coda_Bubonico)** são mais fracos? | **Não.** Nas outras 23 armas com `MultiShotProjectileType`, as cópias só simplificam os efeitos e mantêm 100% dos atributos de combate. |

## Appendix: Complete Special Multishot & VFX-Clone Weapon Index

### Asymmetric MultiShotProjectileType (4 Weapons / 5 Forms) (5)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Latron Prime](https://wfsim.app/weapons/Latron_Prime) | Incarnon Form | Pellet #1: 50+140, 44%/3.4×/30% → #2+: 50+80 (-42.9% AoE), 32%/3.0×/24% |
| [Detron Tenet](https://wfsim.app/weapons/Tenet_Detron) | Primary Fire | Pellets #1–#10: 26 Rad, 18%/2.0×, 26–52 m → #11+: 40 Rad (+53.8%), 4%/1.5×, 13–26 m (Mag Burst unaffected) |
| [Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler) | Atmosphere | Pellet #1: 27% CC / 27% SC → #2+: 25% CC / 25% SC (same 140+235 damage) |
| [Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler) | Archwing | Pellet #1: 50+155 (27%/2.1×) → #2+: 100+205 (+48.8% base!, 25%/2.0×) |
| [Grattler](https://wfsim.app/weapons/Grattler) | Archwing | Pellet #1: 225+310 → #2+: 100+205 (-43.0% base; Atmosphere unaffected) |

### Multishot-to-Damage Conversion (2 Weapons) (2)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Arbucep](https://wfsim.app/weapons/Arbucep) | Atmosphere & Archwing | Fixed 6 missiles; exact (1+MS) multiplier on direct, explosion & DoT base; 1× status frequency |
| [Vondar](https://wfsim.app/weapons/Vondar) | Primary & Alt-Fire | Fixed 6 projectiles; exact (1+MS) multiplier on direct & DoT base; 1× status frequency & gauge hits |

### No-Multishot Explosions & Attacks — takes_multishot: false (19)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Zylok Prime](https://wfsim.app/weapons/Zylok_Prime) | Incarnon Form | 500 direct (M×) + 700 Heat blast (fixed 1× / pull; -40.7% eff. at M=3.3) |
| [Zylok](https://wfsim.app/weapons/Zylok) | Incarnon Form | 400 direct (M×) + 600 Heat blast (fixed 1× / pull) |
| [Braton Prime](https://wfsim.app/weapons/Braton_Prime) | Incarnon Form | 70 direct (M×) + 70 Heat blast (fixed 1× / pull, M41 calibrated) |
| [Braton Vandalizada](https://wfsim.app/weapons/Braton_Vandal) | Incarnon Form | 65 direct (M×) + 65 Heat blast (fixed 1× / pull) |
| [Braton](https://wfsim.app/weapons/Braton) | Incarnon Form | 50 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [Braton-MK1](https://wfsim.app/weapons/MK1-Braton) | Incarnon Form | 50 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [Burston Prime](https://wfsim.app/weapons/Burston_Prime) | Incarnon Form | 13 direct (M×) + 13 Heat blast (fixed 1× / pull) |
| [Burston](https://wfsim.app/weapons/Burston) | Incarnon Form | 3 direct (M×) + 3 Heat blast (fixed 1× / pull) |
| [Trumna Prime](https://wfsim.app/weapons/Trumna_Prime) | Primary Fire | 85 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [Trumna](https://wfsim.app/weapons/Trumna) | Primary Fire | 82 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [Opticor Vandalizada](https://wfsim.app/weapons/Opticor_Vandal) | Charged & Quick | 400/160 direct (M×) + 200/80 Magnetic blast (fixed 1× / pull) |
| [Opticor](https://wfsim.app/weapons/Opticor) | Charged & Quick | 1000/400 direct (M×) + 400/160 Magnetic blast (fixed 1× / pull) |
| [Ambassador](https://wfsim.app/weapons/Ambassador) | Charged Shot | 600 direct (M×) + 800 Electricity blast (fixed 1× / pull) |
| [Battacor](https://wfsim.app/weapons/Battacor) | Charged Shot | 624 direct (M×) + 624 Radiation blast (fixed 1× / pull) |
| [Ferrox](https://wfsim.app/weapons/Ferrox) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [Ferrox Tenet](https://wfsim.app/weapons/Tenet_Ferrox) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [Scourge](https://wfsim.app/weapons/Scourge) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [Scourge Prime](https://wfsim.app/weapons/Scourge_Prime) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [Enkaus](https://wfsim.app/weapons/Enkaus) | Alt-Fire | Whole alt-fire attack & radial ignore multishot |

### Unscaled Center Beam, Single Orb & Blob Caps (5)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Primary Beam | Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS) |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Primary Beam | Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS) |
| [Phage](https://wfsim.app/weapons/Phage) | Primary Beam | Center 1 beam fixed; 6 outer beams scale: 1 + 6 × (1 + MS) |
| [Grimório](https://wfsim.app/weapons/Grimoire) | Alt-Fire Orb | Always 1 orb & 1× final blast; pulse chains to floor(3 × M) bodies at 100% damage |
| [Stug](https://wfsim.app/weapons/Stug) | Base & Incarnon | Single-pull stacks past cap (10 base / 5 Incarnon) are discarded and wait 1.5 s fuse |

### Verified VFX-Only MultiShotProjectileType Clones (23 Weapons — Identical Stats) (23)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Drakgoon](https://wfsim.app/weapons/Drakgoon) | Primary & Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Cernos Mutalista](https://wfsim.app/weapons/Mutalist_Cernos) | Primary & Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Bubônico](https://wfsim.app/weapons/Bubonico) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Bubônico Coda](https://wfsim.app/weapons/Coda_Bubonico) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Paracyst](https://wfsim.app/weapons/Paracyst) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Basmu](https://wfsim.app/weapons/Basmu) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Shedu](https://wfsim.app/weapons/Shedu) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Nataruk](https://wfsim.app/weapons/Nataruk) | Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Alternox](https://wfsim.app/weapons/Alternox) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Alt-Fire | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Alt-Fire | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Latron](https://wfsim.app/weapons/Latron) | Incarnon Form | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Detron](https://wfsim.app/weapons/Detron) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Detron Mara](https://wfsim.app/weapons/Mara_Detron) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Kulstar](https://wfsim.app/weapons/Kulstar) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | All 4 Quills | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | All 4 Quills | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Kompressa](https://wfsim.app/weapons/Kompressa) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Laetum](https://wfsim.app/weapons/Laetum) | Incarnon Form | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |

