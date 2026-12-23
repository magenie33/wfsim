# Tiro Múltiplo Especial e Projéteis Assimétricos

:::infobox
Regra básica | O Tiro Múltiplo comum adiciona acertos idênticos (`M×`). **6 classes especiais** alteram os atributos de cada projétil, convertem Tiro Múltiplo em dano ou ignoram o bônus
Projéteis assimétricos | **`MultiShotProjectileType`** troca os projéteis `#2+` (ou `#11+` na **Detron Tenet**) por outro tipo em **4 armas / 5 formas**
Principal armadilha | Na **Latron Prime** Encarnada, os projéteis `#2+` passam de `140` de dano radial (`44%/3.4×`) para os `80` (`32%/3.0×`) da **Latron** comum. A **Latron Quimérica** mantém os atributos
Tiro Múltiplo → dano | **Arbucep** e **Vondar** mantêm o número de projéteis e multiplicam a base do dano direto, em área e de DoT por `M ÷ 6`, sem rolagens extras de status
Área sem Tiro Múltiplo | **17 formas de acerto instantâneo com dano em área** (**Braton** / **Burston** / **Zylok** Encarnadas, **Trumna**, **Opticor**) geram **1 explosão por disparo**, qualquer que seja o Tiro Múltiplo
Regras em combate | O Tiro Múltiplo acompanha cada bala. Se o primeiro projétil matar, o corpo absorve os demais. **Penetração** refaz a rolagem por corpo e o status Explosivo descarta acúmulos acima de 10
:::

> [!TLDR] Resumo rápido — 5 regras que mudam a escolha dos mods de Tiro Múltiplo
> * **Os projéteis extras da Latron Prime Encarnada usam os atributos da Latron comum.** O projétil `#1` dispara a onda Prime (`140` de dano radial, `44%` de chance crítica, `3.4×` de multiplicador crítico, `30%` de chance de status). **Todos os projéteis extras (`#2+`) usam a onda comum** (`80` de dano radial, `32%` de chance crítica, `3.0×` de multiplicador crítico, `24%` de chance de status). Com mods de crítico, isso rende só **`38.1%`** do dano radial médio do projétil `#1`. A **Latron Quimérica** Encarnada não sofre essa redução e supera a **Latron Prime** em builds de crítico acima de `M = 1.37` no dano total e de `M = 1.58` no radial.
> * **Na Detron Tenet, o efeito se inverte entre builds de crítico e de dano bruto.** Os 10 projéteis básicos causam `26` de Radiação (`18%` de chance crítica, `2.0×` de multiplicador, queda entre `26–52 m`). Os extras dos mods (`#11+`) usam os valores da **Detron** comum (`40` de Radiação, `4%` de chance crítica, `1.5×` de multiplicador, queda entre `13–26 m`). Sem mods de crítico, o disparo primário ganha **`+23%`** de dano bruto além do previsto pela proporção linear. Com crítico, a diferença é de **`-20.6%`** com `+290%` de Tiro Múltiplo. **A rajada do carregador no disparo alternativo** mantém `18% / 2.0×` em todos os projéteis.
> * **Na Archwing, a Grattler Kuva ganha mais que o aumento linear (`+48.8%` por projétil extra).** O projétil `#1` causa `50 + 155 = 205` (`27% / 2.1×`) e os projéteis `#2+` causam `100 + 205 = 305` (`25% / 2.0×`). Com **Primed Dual Rounds** (`+110%`), o dano chega a **`2.58×`** em vez de `2.10×`. A **Grattler** comum na Archwing sofre o efeito oposto (`535 → 305`, `-43.0%`).
> * **Explosões de acerto instantâneo ignoram o Tiro Múltiplo, apesar do valor no Arsenal.** Nas **17 formas** com esse tipo de explosão, incluindo **Braton Prime**, **Burston Prime** e **Zylok Prime** Encarnadas, **Trumna Prime** e **Opticor Vandalizada**, o Arsenal multiplica o dano radial pelo Tiro Múltiplo, mas ocorre **exatamente 1 explosão por disparo**. Com `M = 3.3`, o dano total da **Zylok Prime** Encarnada chega só a **`1.96×`** (perda de `-40.7%`).
> * **Arbucep e Vondar convertem Tiro Múltiplo em um multiplicador contínuo de dano, sem rolagens extras de status.** Nenhuma dispara um 7º projétil. A `Base Modificada` dos acertos diretos, explosões e DoTs recebe o fator exato `M ÷ 6`, sem variação aleatória da parte fracionária nem aumento da frequência de status.

## Fórmulas principais {#key-formulas}

| Classe especial | Fórmula efetiva | Aplicação e exceções |
| --- | --- | --- |
| **`MultiShotProjectileType` assimétrico** | `Shot = B × D_own + (M - B) × D_ms` (`M ≥ B`) | **4 armas / 5 formas** (**Latron Prime** Encarnada, disparo primário da **Detron Tenet**, **Grattler Kuva** na atmosfera/Archwing, **Grattler** na Archwing). Outras **23** usam cópias com os mesmos atributos e efeitos simplificados |
| **Tiro Múltiplo → dano** | `Dmg_per_missile = Base × (M ÷ B)` · `SC = unchanged` | **Arbucep** (`B = 6`), disparos primário e alternativo da **Vondar** (`B = 6`). O fator contínuo alcança a base do DoT sem rolagens extras de status |
| **Área de acerto instantâneo (`takes_multishot: false`)** | `Shot = M × D_direct + 1 × D_radial` | **17 formas** (**Braton/Burston/Zylok** Encarnadas, **Trumna**, **Opticor**, **Ambassador**, **Battacor**) + **5** ataques de arremesso ou disparo alternativo |
| **Feixe central fixo** | `Beams = 1 + (B - 1) × (1 + MS)` | **Phantasma / Phantasma Prime** (`B = 6`), **Phage** (`B = 7`). O feixe central fica em `1×` |
| **Orbe único** | `Orbs = 1` · `Bodies_per_pulse = floor(3 × M)` · `Blast = 1×` | O disparo alternativo do **Grimório** sempre lança 1 orbe. Tiro Múltiplo aumenta os alvos por pulso (`100%` do dano a cada salto) |
| **DoT de feixes fundidos** | `Direct × M` · `Status × M` → **`DoT × M²`** (borda da esfera `1×`) | Todos os feixes contínuos (veja [Armas de Feixe](/pt/mechanics/beam-weapons)). **31** esferas terminais ficam em `1×` |

---

## 1. Tiro Múltiplo comum e as 6 classes especiais {#overview}

Em uma arma comum com Tiro Múltiplo base `B` e valor após os mods `M = B × (1 + MS)`, valem estas regras.
* Cada disparo gera `floor(M)` projéteis garantidos e tem probabilidade de `fract(M)` de gerar mais um. Com `M = 2.3`, saem `2` projéteis em `70%` dos disparos e `3` em `30%`.
* Todos os projéteis têm **dano, chance e multiplicador de crítico, chance de status, queda de dano e explosão radial idênticos**.

Na Evolution Engine, **seis classes fogem da regra uniforme de `M×`**.

:::diagram multishot-split

| Classe | Regra do motor | Acerto direto | Explosão / propagação | Frequência de status | Armas de destaque |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · Projéteis assimétricos** | `MultiShotProjectileType` nos projéteis `> B` | Depende do projétil | Depende do projétil | `SC` de cada tipo | **Latron Prime** (Encarnada), **Detron Tenet**, **Grattler Kuva**, **Grattler** |
| **2 · Tiro Múltiplo → dano** | Fator fixo `M ÷ B` (`B` projéteis) | Linear em `M` (sem sorteio) | Linear em `M` (inclui DoT) | **`1×` fixo** | **Arbucep**, **Vondar** |
| **3 · Área sem Tiro Múltiplo** | `takes_multishot: false` no dano radial ou ataque | `M×` | **`1×` fixo por disparo** | Direto `M×`, área `1×` | **Braton / Burston / Zylok** Encarnadas, **Trumna**, **Opticor**, **Ferrox** |
| **4 · Feixe central fixo** | `1 + (B - 1) × (1 + MS)` | Pouco abaixo do linear | — | Proporcional aos feixes (DoT `M²`) | **Phantasma / Phantasma Prime**, **Phage** |
| **5 · Orbe único / limite de massas** | `1` orbe ganha saltos / excedente descartado | `1` entidade | `floor(3 × M)` alvos / limite | Por salto / com limite | Disparo alternativo do **Grimório**, **Stug / Encarnada** |
| **6 · Feixe fundido e esfera** | Fusão no mesmo alvo, `radius_takes_multishot: false` | `M×` (1 rolagem de crítico) | Borda da esfera **`1×`** | DoT **`M²`** no acerto direto | **Torid** Encarnada, **Ignis Quimérica**, **Boar Prime** Encarnada |

---

## 2. Projéteis assimétricos de Tiro Múltiplo (`MultiShotProjectileType`) {#asymmetric-projectiles}

O comportamento de disparo de projéteis do Warframe (`LotusWeaponProjectileFireBehavior`) tem dois campos distintos.
* **`projectileType`** gera os projéteis das `fireIterations` próprias da arma, de `1` a `B`.
* **`MultiShotProjectileType`** gera **todos os projéteis extras dos bônus de Tiro Múltiplo**, de `B + 1` a `N`.

Para que serve esse campo? Em **27 armas de jogador**, cópias simplificadas `...MS` eliminam rastros de partículas pesados e sons em repetição nos projéteis extras. Em **23 delas**, a cópia `...MS` mantém todos os atributos de combate do projétil original. Em **4 armas (5 formas de uso)**, `MultiShotProjectileType` aponta para **outro projétil**, geralmente herdado da arma comum que deu origem à versão Prime ou de Adversário. Assim, os projéteis extras têm **valores completamente diferentes de dano, crítico, status ou queda de dano**.

:::widget multishot-asymmetry

### Latron Prime e Latron Quimérica nas formas Encarnadas {#latron-prime}

A maior armadilha do Arsenal está na **Latron Prime** Encarnada.
* A **Latron Prime** Encarnada usa `projectileType = PrimeLatronIncarnonAltFireWaveProj` e `MultiShotProjectileType = LatronIncAltFireWaveMSProj`, a onda da **Latron** comum.
* A **Latron Quimérica** Encarnada usa `MultiShotProjectileType = ""`. **Todos os projéteis mantêm os atributos da versão Quimérica**. O bônus de dano base da Evolução II também é maior, `+12` contra `+6` da Prime.

| Arma e projétil | Direto (Colisivo) | Radial (Perfurante + Ígneo) | Chance crítica | Mult. crítico | Chance de status | Média radial com mods de crítico (`+200%` de chance / `+120%` de dano) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Latron Prime** Encarnada — **Projétil `#1`** | `50` | **`140`** (`70 + 70`) | **`44%`** | **`3.4×`** | **`30%`** | **`1,337.5`** (`100%`) |
| **Latron Prime** Encarnada — **Projéteis `#2+`** | `50` | **`80`** (`40 + 40`, **`-42.9%`**) | **`32%`** | **`3.0×`** | **`24%`** | **`510.1`** (**`38.1%`** de `#1`) |
| **Latron Quimérica** Encarnada — **Todos os projéteis** | `50` | **`100`** (`50 + 50`) | **`48%`** | **`3.4×`** | **`28%`** | **`1,033.1`** (sem redução) |
| **Latron** Encarnada — **Todos os projéteis** | `50` | `80` (`40 + 40`) | `32%` | `3.0×` | `24%` | `510.1` |

* **Evoluções de bônus fixo afetam os dois tipos.** Com **Riddled Target** (`+6` de dano base na Prime), o projétil `#1` passa a causar `56 + 146` e os projéteis `#2+` passam a causar `56 + 86`. **Critical Parallel** (`+24%` de chance crítica base, `+0.2×` de multiplicador crítico base) eleva `#1` a `68% / 3.6×` e `#2+` a `56% / 3.2×`. A diferença de crítico diminui um pouco, mas o dano radial continua em `140` contra `80`.

:::example Comparação entre Latron Prime e Latron Quimérica Encarnadas (+200% de chance crítica, +120% de dano crítico)
Com **Critical Delay** (`+200%` de chance crítica) e **Vital Sense** (`+120%` de dano crítico), sem contar as evoluções de dano base (`+6` na Prime e `+12` na Quimérica) nem a cadência `+10%` maior da Quimérica (`3.67` contra `3.33`).

| Tiro Múltiplo `M` | Radial da **Latron Prime** | Ganho da Prime frente a `M` | Radial da **Latron Quimérica** | Quimérica vs. Prime (radial) | Quimérica vs. Prime (total por disparo) |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **`1.0`** (sem Tiro Múltiplo / **Primary Acuity**) | **`1,337.5`** | `1.00×` | `1,033.1` | `-22.8%` | `-14.6%` |
| **`1.9`** (**Split Chamber** `+90%`) | `1,796.6` | `1.34×` (`-29.3%` de perda) | **`1,962.9`** | **`+9.3%`** | **`+15.0%`** |
| **`3.3`** (**Galvanized Chamber** no máximo) | `2,510.7` | **`1.88×`** (`-43.1%` de perda) | **`3,409.3`** | **`+35.8%`** | **`+37.4%`** |

* **Ponto de virada por disparo** — a **Latron Quimérica** supera a **Latron Prime** em **`M = 1.37`** no total e **`M = 1.58`** no radial, antes mesmo de aproveitar todo o bônus de **Split Chamber**. A cadência (`3.67` contra `3.33`) e o dano da Evolução II (`+12` contra `+6`) ampliam a vantagem da Quimérica em DPS sustentado.
:::

> [!BUILD]
> Na **Latron Prime** Encarnada, **Galvanized Chamber** (`+230%` de Tiro Múltiplo) rende só `~2.05×` de dano total em vez de `3.30×` (`~1.88×` no radial). Para **Tiro Múltiplo e dano radial dos ricochetes**, a **Latron Quimérica** Encarnada é superior acima de `M = 1.6`. Se preferir a **Latron Prime**, **Primary Acuity** fixa o Tiro Múltiplo em `1.0` e concentra `100%` do dano nos atributos completos de `44% / 3.4×` do projétil `#1`. Essa opção ou uma build focada em pontos fracos e remoção de armadura evita a perda radial de `62%` nos projéteis `#2+`.

### Detron Tenet — disparo primário e rajada do carregador {#tenet-detron}

Na **Detron Tenet**, a mudança de build pode **inverter o efeito** do Tiro Múltiplo.
* O **disparo primário** (`fireIterations = 10`) usa `MultiShotProjectileType = .../CorpusHandShotgun/CannonProjectileMS` da **Detron** comum. Os projéteis **`#1–#10`** usam os atributos da **Detron Tenet** e os **`#11+`**, os da **Detron** comum. **A Radiação base é maior (`40` contra `26`, `+53.8%`), mas o crítico cai muito (`4% / 1.5×` contra `18% / 2.0×`) e as distâncias de queda de dano caem pela metade (`13–26 m` contra `26–52 m`).**
* A **rajada do carregador no disparo alternativo** usa `MultiShotProjectileType = ""`. **Todos os projéteis mantêm `26` de Radiação, `18%` de chance crítica, `2.0×` de multiplicador crítico, `10%` de chance de status e queda de dano entre `26–52 m`**.
* O bônus de Valência do progenitor e os mods afetam os dois tipos normalmente. Com `+50%` de dano Ígneo do progenitor, a base dos projéteis `#1–#10` passa a `39` e a dos `#11+` passa a `60`.

| Modo e projéteis | Radiação base | Chance crítica | Mult. crítico | Status | Queda de dano (mín.) | Média por projétil sem mods | Média com crítico (`+187%` de chance / `+110%` de dano) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Primário — Projéteis `#1–#10`** (e toda a **rajada do carregador**) | `26` | **`18%`** | **`2.0×`** | `10%` | `26–52 m` (`18`) | `30.68` | **`68.98`** |
| **Primário — Projéteis `#11+`** (Tiro Múltiplo) | **`40`** (`+53.8%`) | **`4%`** (`-78%`) | **`1.5×`** | `9%` | **`13–26 m`** (`14`) | **`40.80`** (`+33.0%`) | **`49.87`** (`-27.7%`) |

:::example Detron Tenet com e sem mods de crítico (+230% e +290% de Tiro Múltiplo)
* **Build de dano bruto ou status** (sem mods de crítico)
  * Com `+230%` de Tiro Múltiplo (`33` projéteis = `10` originais + `23` extras), a média do disparo primário é `10 × 30.68 + 23 × 40.80 =` **`1,245.2`** (`4.06×` do valor base, **`+23.0%` acima** dos `1,012.4` por bala da rajada do carregador).
* **Build de crítico** (**Primed Pistol Gambit** `+187%` + **Primed Target Cracker** `+110%`)
  * Com `+290%` de Tiro Múltiplo (**Galvanized Diffusion** `+230%` + **Lethal Torrent** `+60%` = `39` projéteis), **`29` dos `39` projéteis (`74.4%`) ficam com `4%` de chance crítica e `1.5×` de multiplicador**. A média do disparo primário é `10 × 68.98 + 29 × 49.87 =` **`2,136.1`** (`3.10×`), contra `2,690.3` (`3.90×`) da rajada do carregador, uma diferença de **`-20.6%` por bala**. Após `13 m` a perda aumenta, pois a queda de dano ocorre entre `13–26 m`.
:::

> [!BUILD]
> No disparo primário da **Detron Tenet**, priorize **dano elemental bruto, status e Empoderamento da Cascada** a curta distância (`<13 m`) para aproveitar os `40` de Radiação base dos projéteis `#11+`. Reserve **builds de crítico** para a **rajada do carregador** (ou **Pistol Acuity** para pontos fracos), em que `100%` dos projéteis mantêm `18%` de chance crítica e `2.0×` de multiplicador.

### Grattler Kuva e Grattler na atmosfera e na Archwing {#grattler-family}

As duas Arquearmas da família Grattler herdam um projétil de Tiro Múltiplo da Archwing (`GrattlerWavProjSpaceMS`, `100` de dano direto + `205` de Explosivo, `25%` de chance crítica, `2.0×` de multiplicador e `25%` de chance de status), com **efeitos opostos**.

| Variante e uso | Projétil `#1` (direto + Explosivo) | Crítico / status de `#1` | Projéteis `#2+` (direto + Explosivo) | Crítico / status de `#2+` | Razão (`#2+ ÷ #1`) | **Primed Dual Rounds** (`+110%`, `M = 2.1`) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Grattler Kuva** (Atmosfera) | `140 + 235 = 375` | `27% / 2.0× / 27%` | `140 + 235 = 375` | **`25% / 2.0× / 25%`** | `0.984×` (`-1.6%`) | `2.08×` (quase linear) |
| **Grattler Kuva** (Archwing) | `50 + 155 = 205` | `27% / 2.1× / 27%` | **`100 + 205 = 305`** (`+48.8%`) | `25% / 2.0× / 25%` | **`1.434×`** (**acima do linear**) | **`2.58×`** (`+22.7%` de bônus) |
| **Grattler** (Archwing) | `225 + 310 = 535` | `25% / 2.0× / 25%` | **`100 + 205 = 305`** (`-43.0%`) | `25% / 2.0× / 25%` | **`0.570×`** (`-43.0%` de perda) | **`1.63×`** (`-22.5%` de perda) |
| **Grattler** (Atmosfera) | `225 + 310 = 535` | `25% / 2.0× / 25%` | *Sem troca* | *Idênticos* | `1.000×` | `2.10×` (exato) |

* Na **Archwing**, o projétil original da **Grattler Kuva** causa apenas `50 + 155`, mas `MultiShotProjectileType` ainda aponta para `GrattlerWavProjSpaceMS` (`100 + 205`). Assim, **cada projétil extra é `+43.4%` mais forte**.

### 23 armas com `MultiShotProjectileType` que só altera os efeitos {#vfx-clones}

A análise completa do banco de armas do cliente confirmou que **outras 23 armas de jogador** usam `MultiShotProjectileType` apenas para remover rastros e sons. **Dano, crítico, status e queda de dano são 100% idênticos**.
* **Primárias (15)**: **Bramma Kuva**, **Drakgoon**, **Cernos Mutalista**, **Bubônico**, **Bubônico Coda**, **Paracyst**, **Basmu**, **Shedu**, **Nataruk** (carregada), **Alternox**, **Alternox Prime**, **Panthera Prime**, **Phantasma** (alternativo), **Phantasma Prime** (alternativo), **Latron** (Encarnada).
* **Secundárias (8)**: **Detron**, **Detron Mara**, **Kulstar**, **Hystrix** (todos os 4 espinhos), **Hystrix Prime** (todos os 4 espinhos), **Kompressa**, **Kompressa Prime**, **Laetum** (Encarnada).

As armas dessa lista **não sofrem nenhuma penalidade oculta** nos projéteis extras.

---

## 3. Conversão de Tiro Múltiplo em dano (`Arbucep` e `Vondar`) {#multishot-to-damage}

**Arbucep** (`B = 6`, seis mísseis de elementos fixos, um de cada tipo Explosivo, Corrosivo, Gasoso, Magnético, Radiação e Viral) e **Vondar** (`B = 6`, tanto na onda de escopeta primária quanto na salva alternativa de mísseis teleguiados) usam `multishot_adds_damage: true`.

```text
Projéteis disparados = B (sempre 6, nunca 7 ou mais)
Fator de dano por projétil = M ÷ B = 1 + MS%   (fator contínuo exato, sem sorteio)
Base Modificada de acertos diretos, explosões e DoT × (1 + MS%)
Chance de status por míssil = inalterada (1×, sem multiplicar por M)
```

1. **Sem sorteio da parte fracionária** — com `+110%` de Tiro Múltiplo (`M = 12.6`), uma arma comum de 6 projéteis dispara `12` (`40%`) ou `13` (`60%`). A **Arbucep** dispara `6` mísseis com multiplicador exato de **`2.10×`** cada.
2. **O fator entra na base do DoT (`Base Modificada`)** — em testes com a **Arbucep** (`+110%` de Tiro Múltiplo, vulnerabilidade a Gasoso `×1.5`), a explosão do míssil de gás passou de `228 × 1.5 = 342` para `228 × 2.1 × 1.5 =` **`718`**. Cada tique de DoT Gasoso chegou a `0.5 × (228 × 2.1 + 1) × 1.5 =` **`360`**, confirmando o fator integral de `2.1×` na base do DoT.
3. **Sem rolagens extras de status nem ativações adicionais por acerto** — em armas de feixe, o tique fundido multiplica o dano base e a chance de status, gerando DoTs em `M²`. A chance de status por míssil fica fixa na **Arbucep** (`34.9%`) e na **Vondar** (`11%`). O Tiro Múltiplo aumenta o dano direto e o DoT **linearmente (`1 + MS%`)**, sem acelerar os acúmulos de status ou a carga por acerto.

> [!BUILD]
> Sempre equipe Tiro Múltiplo na **Arbucep** e na **Vondar**. Ele funciona como **multiplicador independente de dano**, inclusive para DoTs. A barra do disparo alternativo da **Vondar** continua exigindo 18 acertos no mesmo ritmo e os acúmulos de status por disparo não dobram.

---

## 4. Explosões e ataques que ignoram Tiro Múltiplo (`takes_multishot: false`) {#no-multishot-aoe}

### Dano em área de acerto instantâneo — 1 explosão por disparo {#hitscan-aoe}

Nas **17 formas de acerto instantâneo em área de armas de fogo**, o raio direto acompanha o Tiro Múltiplo (`M×`), mas **a explosão radial ocorre uma única vez por disparo (`1×`)**. A dica do Arsenal multiplica incorretamente o dano radial por `M`.

```text
Dano médio real por disparo = M × D_direct + 1 × D_radial
Eficiência do Tiro Múltiplo = (M × D_direct + D_radial) ÷ (M × (D_direct + D_radial))
```

| Família (17 formas) | Base direta | Base radial (`1×` por disparo) | Raio | Valor nominal com `M = 3.3` | **Ganho real com `M = 3.3`** | Perda de eficiência |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Zylok Prime** (Encarnada) · **Zylok** (Encarnada) | `500` · `400` | **`700`** · **`600`** | `6.0 m` | `3.30×` | **`1.96×`** · **`1.92×`** | **`-40.7%`** · **`-41.8%`** |
| **Braton** / **Braton-MK1** / **Braton Prime** / **Braton Vandalizada** (Encarnada) | `50`–`70` | **`50`–`70`** (`50%` do total) | `3.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **Burston** / **Burston Prime** (Encarnada) | `3` · `13` | **`3` · `13`** (`50%` do total) | `2.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **Battacor** (carregado) | `624` | **`624`** (`50%` do total) | `3.4 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **Ambassador** (carregado) | `600` | **`800`** (`57%` do total) | `6.0 m` | `3.30×` | **`1.99×`** | **`-39.8%`** |
| **Trumna** / **Trumna Prime** (primário) | `82` · `85` | **`50`** | `1.6 m` | `3.30×` | **`2.43×`–`2.45×`** | **`-25.8%`** |
| **Opticor** / **Opticor Vandalizada** (carregado e rápido) | `1000` · `400` | **`400` · `200`** | `6.0` / `4.6 m` | `3.30×` | **`2.64×` · `2.53×`** | **`-20.0%`–`-23.2%`** |

* **Medição em jogo** — na **Braton Prime** Encarnada com `M = 2.5`, a rajada mínima de duas balas gera cerca de `5` acertos diretos e **exatamente `2` explosões**, 1 por disparo, nunca 1 por projétil.

### Arremessos, ataques especiais e esferas de feixe sem bônus de Tiro Múltiplo {#non-scaling-attacks}

1. **5 ataques inteiros com `takes_multishot: false`** — os arremessos de **Ferrox**, **Ferrox Tenet**, **Scourge** e **Scourge Prime** e o disparo alternativo de **Enkaus** ignoram totalmente o Tiro Múltiplo. Os mods acrescentam `0%` de dano ao arremesso da lança ou ao ataque alternativo.
2. **31 esferas terminais de feixe (`radius_takes_multishot: false`)** — em feixes contínuos com área terminal, como **Torid** Encarnada (esfera de `2.3 m`), **Ignis Quimérica**, **Boar Prime** Encarnada, **Glaxion Vandalizada**, **Gaze** (primária) e **Catabolista**, só o alvo direto recebe o Tiro Múltiplo fundido `M`. Os inimigos atingidos apenas pela borda da esfera e as cadeias que partem deles ficam em **`1×`**. Veja as regras completas em [Armas de Feixe](/pt/mechanics/beam-weapons).

> [!BUILD]
> Na **Zylok Prime** Encarnada, `58%` do dano base vem da explosão Ígnea fixa em `1×`. **Pistol Acuity** (`+350%` de dano e chance crítica em pontos fracos, Tiro Múltiplo fixo em `1.0`) compete bem mais de perto com **Galvanized Diffusion** do que sugere o Arsenal. O Tiro Múltiplo multiplica apenas os `500` de dano direto e deixa intactos os `700` da explosão.

---

## 5. Ganhos não proporcionais — feixe central, orbe único e limite de massas {#non-proportional}

### Feixe central fixo (`Phantasma` e `Phage`) {#center-beam}

Nas escopetas de vários feixes, **1 feixe central** fica fixo. O Tiro Múltiplo multiplica apenas o anel externo.

```text
Feixes efetivos = 1 + (B - 1) × (1 + MS%)
```

| Arma | Base `B` (externos + central) | `+120%` de Tiro Múltiplo (`2.2×`) | Previsão linear | `+230%` de Tiro Múltiplo (`3.3×`) | Previsão linear |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Phantasma** / **Phantasma Prime** | `6` (`5 + 1`) | **`12.0`** (`2.00×`) | `13.2` (`-9.1%`) | **`17.5`** (`2.92×`) | `19.8` (`-11.6%`) |
| **Phage** | `7` (`6 + 1`) | **`14.2`** (`2.03×`) | `15.4` (`-7.8%`) | **`20.8`** (`2.97×`) | `23.1` (`-10.0%`) |

Como os feixes contínuos fundem todos os `12.0` ou `17.5` feixes em 1 tique (DoT em `M²`), o Tiro Múltiplo continua sendo o atributo individual mais forte nas duas armas. O resultado fica apenas `8–12%` abaixo da previsão simples `B × (1 + MS)`.

### Tiro Múltiplo convertido em saltos de um orbe (disparo alternativo do `Grimório`) {#grimoire-orb}

O disparo alternativo do **Grimório** sempre lança **1 único orbe**, nunca 2 ou mais. Após `6 s`, ocorre **1 explosão fixa de `200` de dano Elétrico (`takes_multishot: false`)**. O Tiro Múltiplo aumenta o número de inimigos atingidos por pulso a cada `1 s`, incluindo o alvo inicial do orbe, com `100%` de dano por salto, sem redução.

```text
Alvos atingidos por pulso = floor(3 × M)
```

| Tiro Múltiplo `M` | `1.0` | `1.6` | `2.1` | `2.7` | `3.6` | `3.9` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Alvos por pulso (medição em jogo)** | **`3`** | **`4`** | **`6`** | **`8`** | **`10`** | **`11`** |

* Contra **um único alvo**, o Tiro Múltiplo acrescenta `0%` ao dano do orbe alternativo do **Grimório**, pois cada pulso atinge esse 1 inimigo uma vez. Em **grupos**, cada `+1.0` de Tiro Múltiplo acrescenta `3` acertos por segundo, cada um com `280` de dano Elétrico integral e status Elétrico garantido. Isso multiplica diretamente a geração de acúmulos dos mods de Invocação do Tomo.

### Excesso de acúmulos e espera pela explosão (`Stug` e `Stug` Encarnada) {#stug-blobs}

Na **Stug** (limite de `10` acúmulos) e na **Stug** Encarnada (limite de `5`), os projéteis se fundem em uma única massa aderente no impacto. Se um disparo já exceder o limite (`M > 10` na comum ou `M > 5` na Encarnada), **o excedente é descartado sem detonação imediata**. Mesmo formada no limite, a massa espera os `1.5 s` completos do pavio para explodir.

---

## 6. Regras em combate e armadilhas na escolha de mods {#runtime-rules}

### Tiro Múltiplo por bala — bloqueio por corpos e Penetração {#rides-the-round}

Testes em jogo mostram como o Tiro Múltiplo interage com a morte do alvo, as rajadas e a **Penetração**.
1. **O corpo absorve os demais projéteis da bala.** Os acertos de Tiro Múltiplo de uma bala seguem a mesma trajetória e são processados em sequência. Se o projétil `#1` matar o inimigo, o corpo absorve os projéteis `#2..N` daquela bala e protege quem está atrás. A explosão radial do projétil `#1` ainda atinge os inimigos vivos ao redor.
2. **Para o bloqueio por corpos, a rajada conta como um disparo.** Uma rajada de 3 balas da **Burston** contra o inimigo da frente com 1 de Vida gasta 3 balas e mata só esse inimigo, a menos que haja **Penetração**.
3. **A Penetração refaz a rolagem de Tiro Múltiplo a cada corpo atravessado.** Se uma bala atravessar o inimigo A e atingir B, o jogo sorteia novamente os projéteis para B, com testes independentes de crítico e status. Um corpo à frente não bloqueia a bala perfurante.

### Descarte de acúmulos de Explosivo com Tiro Múltiplo alto {#blast-overflow}

Quando um disparo com Tiro Múltiplo alto, como o da **Boar Prime** com `17+` projéteis em um quadro, completa **10 acúmulos de Explosivo** antes de terminar, aplicam-se duas regras.
* O 10º acúmulo detona a área completa de `5 m` e **todos os efeitos de Explosivo restantes do mesmo disparo são descartados**. Sobram `0` acúmulos, sem iniciar outra sequência.
* **Os Arcanos continuam sendo ativados.** Os efeitos descartados ainda exibem o ícone e ativam Arcanos como **Empoderamento da Cascada** a cada ocorrência. São 16 instâncias de dano fixo para 16 efeitos, mesmo que só 10 contribuam para a detonação.

### Etapas do cálculo de Tiro Múltiplo nas evoluções — base, soma e custo de munição {#evo-brackets}

Os bônus de Tiro Múltiplo das evoluções Encarnadas entram em etapas diferentes do cálculo.

| Tipo | Fórmula | Evoluções de exemplo | Efeito na build |
| --- | --- | --- | --- |
| **Aumento fixo da base** | `(B + ΔB) × (1 + MS_mods)` | **Bronco / Bronco Prime** (*Rain of Lead*) | **Todos os mods de Tiro Múltiplo multiplicam o bônus**, com grande ganho |
| **Soma com os mods** | `B × (1 + MS_mods + ΔMS)` | **Cestra** (*Fortress Salvo*), **Latron** (*Riddled Target*), **Strun** (*Blazing Barrel*) | Soma-se a **Galvanized Chamber** / **Galvanized Diffusion** |
| **Soma fixa após os mods** | `B × (1 + MS_mods) + ΔFlat` | **Torid** (*Final Fusillade* `+3` na última bala), **Furis** (*Stormburst* `+0.4` por acúmulo) | O bônus não muda nem se dilui com mods de Tiro Múltiplo |
| **Tiro Múltiplo com custo de munição** | O bônus de dano afeta **apenas os projéteis extras `M - B`** | **Torid** (*Plentiful Mayhem*), **Braton** (*Munitions Grit*) | Ganho de **`0%`** sem mods de Tiro Múltiplo. Projéteis extras consomem mais munição ou cargas. Em feixes, só a parcela `(M - 1)` recebe o bônus |

---

## 7. Mitos e realidade {#misconceptions}

> [!MYTH]
> **Myth**: A Latron Prime Encarnada é superior à Latron Quimérica Encarnada em qualquer build.
> **Reality**: Na **Latron Prime** Encarnada, todos os projéteis extras (`#2+`) usam a **Latron** comum (`80` de dano radial, `32%` de chance crítica, `3.0×` de multiplicador, `24%` de chance de status). Com crítico, rendem só `38.1%` do dano radial do projétil `#1`. A **Latron Quimérica** mantém os atributos e ganha mais dano base na Evolução II (`+12` contra `+6`). Acima de `M = 1.6`, a **Latron Quimérica** supera claramente a **Latron Prime** (`+35.8%` de dano radial por disparo com `M = 3.3`).

> [!MYTH]
> **Myth**: Toda arma com `MultiShotProjectileType` tem projéteis extras enfraquecidos.
> **Reality**: Das **27 armas de jogador** com `MultiShotProjectileType`, **23** (**Bramma Kuva**, **Laetum**, **Bubônico**, **Bubônico Coda**, **Kompressa Prime**, **Nataruk**, **Shedu**, **Detron Mara** etc.) usam cópias que só alteram imagem e som, com **atributos de combate 100% idênticos**. Só **4 armas / 5 formas** têm diferenças, e os projéteis extras da **Grattler Kuva (Archwing)** são **`+43.4%` mais fortes**.

> [!MYTH]
> **Myth**: O bug de Tiro Múltiplo da Detron Tenet sempre reduz o dano.
> **Reality**: Os projéteis extras (`#11+`) têm **`40` de Radiação base** (`+53.8%` sobre os `26` originais), mas só `4%` de chance crítica, `1.5×` de multiplicador e queda de dano entre `13–26 m`. Em até `13 m`, builds de dano bruto ou status sem crítico ganham **`+23%`** além da previsão linear no disparo primário. A perda expressiva (`-20.6%`) ocorre com mods de crítico. A **rajada do carregador** evita o bug por completo.

> [!MYTH]
> **Myth**: O Arsenal mostra o efeito correto do Tiro Múltiplo no dano das explosões de Braton / Burston / Zylok Encarnadas.
> **Reality**: Todas as **17 formas de acerto instantâneo em área** geram **exatamente 1 explosão por disparo** (`takes_multishot: false`), independentemente do multiplicador exibido no Arsenal.

> [!MYTH]
> **Myth**: Tiro Múltiplo multiplica os efeitos de status da Arbucep ou a quantidade de orbes do Grimório.
> **Reality**: **Arbucep** e **Vondar** aplicam o multiplicador exato de dano `(1 + MS%)` aos 6 mísseis fixos, inclusive na base do DoT, com `0%` de aumento na frequência de status. O **Grimório** sempre lança **1 orbe** e converte Tiro Múltiplo em **`floor(3 × M)`** alvos encadeados por pulso.

> [!MYTH]
> **Myth**: Com Tiro Múltiplo alto em uma arma de alvo único, os projéteis restantes atingem automaticamente os inimigos atrás do alvo abatido.
> **Reality**: O Tiro Múltiplo acompanha a bala. Se o projétil `#1` matar o alvo, o corpo absorve os demais projéteis daquela bala. Para atingir quem está atrás, é preciso **Penetração**, que refaz a rolagem a cada corpo, ou explosões em área.

---

## 8. Resumo para consulta rápida {#summary}

| Pergunta | Resposta |
| --- | --- |
| Quais armas mudam os atributos dos projéteis extras? | Apenas **4 armas / 5 formas**. **Latron Prime** Encarnada (mais fraca), **Detron Tenet** primária (base maior, crítico bem menor, queda mais cedo), **Grattler Kuva** na atmosfera (`-2%` de chance crítica e de status) e na Archwing (**`+48.8%` de dano base**), além da **Grattler** na Archwing (`-43%`). |
| Por que a **Latron Quimérica** Encarnada supera a **Latron Prime** Encarnada com Galvanized Chamber? | Os projéteis `#2+` da Prime usam a **Latron** comum (`80` de dano radial, `32%/3.0×`). A Quimérica mantém `100` de dano radial e `48%/3.4×` em todos. |
| Como evitar os projéteis extras com `4%` de chance crítica da **Detron Tenet**? | Use a **rajada do carregador** (`MultiShotProjectileType=""`) ou monte o disparo primário para dano bruto sem crítico, status e **Empoderamento da Cascada** em até `13 m`. |
| Tiro Múltiplo aumenta o DoT de **Arbucep** e **Vondar**? | **Sim.** O fator exato `(1 + MS%)` entra na `Base Modificada` dos acertos diretos, explosões e DoTs, sem variação aleatória ou rolagens extras de status. |
| Por que **Braton / Burston / Zylok** Encarnadas perdem 35–41% de eficiência de Tiro Múltiplo? | A explosão de acerto instantâneo usa **`takes_multishot: false`** e ocorre só 1 vez por disparo, apesar da multiplicação exibida no Arsenal. |
| Como o Tiro Múltiplo funciona em **Phantasma / Phage** e no disparo alternativo do **Grimório**? | **Phantasma** / **Phage** mantêm o feixe central fixo (`1 + (B - 1) × (1 + MS)`). O **Grimório** mantém 1 orbe e atinge **`floor(3 × M)`** alvos por pulso. |
| Os projéteis extras de **Bramma Kuva**, **Laetum**, **Kompressa Prime** ou **Bubônico Coda** são mais fracos? | **Não.** Nas outras 23 armas com `MultiShotProjectileType`, as cópias só simplificam os efeitos e mantêm 100% dos atributos de combate. |
