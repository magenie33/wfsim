> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/pt/mechanics/beam-weapons | Simulator: https://wfsim.app/pt/mechanics/beam-weapons#beam-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/beam-weapons | Reuse: https://wfsim.app/pt/reuse

# Armas de Feixe

- **Tipo de Disparo**: `Contínuo` (Held) — 1 tique de dano a cada `1 ÷ Cadência de Tiro` s
- **Economia de Munição**: **0.5 munição/tique** padrão · **1.0/tique** em barras de carga Encarnadas e feixes específicos
- **Curva de Aquecimento**: Começa no piso da arma (geralmente **20%**), sobe em **0.6 s**, mantém **0.8 s** ao cessar fogo e decai em **1.2 s**
- **Regra de Tiro Múltiplo**: Feixes se fundem em **1 tique**: Direto `× M`, Status `× M`, Crítico **1×** → **DoTs escalam em `M²`**
- **Penetração**: Qualquer esfera de dano terminal (`radius > 0`) trava a profundidade de Penetração em **0**
- **Acertos na Cabeça**: Apenas acertos diretos do feixe principal e de Penetração (esferas, cadeias e tentáculos travam no corpo)


> [!TLDR] Resumo Rápido — 5 Regras que Mudam Como Você Monta Armas de Feixe
> * **Tiro Múltiplo eleva seus DoTs ao quadrado (`M²`)**: Os acertos extras de Tiro Múltiplo se fundem em um único tique — multiplicando tanto a taxa de aplicação de status (`× M`) quanto o dano base por acúmulo (`× M`). Para Ígneo, Tóxico, Elétrico, Gasoso e Cortante, **3× de Tiro Múltiplo gera 9× de DPS de DoT** (três vezes o que um rifle obtém).
> * **O Tique 1 NÃO é um valor fixo de 20%**: O relógio de aquecimento avança `1 ÷ Cadência de Tiro` *antes* do Tique 1 ser resolvido, portanto cadências mais altas abrem com um % menor no tique inicial simplesmente porque o Tique 1 acerta mais cedo — e todo acúmulo de DoT aplicado durante o aquecimento fixa permanentemente esse dano menor.
> * **Recargas curtas nunca perdem o aquecimento**: Parar de atirar preserva 100% do aquecimento por **0.8 s** por alvo. A **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (recarga de 0.5 s) permanece em 100%; a **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)** (recarga de 2.0 s) reseta totalmente do zero.
> * **Penetração não funciona em feixes com esfera terminal**: Qualquer feixe com raio de dano terminal (`radius > 0`) — incluindo **[Torid](https://wfsim.app/weapons/Torid) (Encarnado)**, **[Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)** e **[Catabolista](https://wfsim.app/weapons/Catabolyst)** — trava a Penetração em **0**. Guarde mods de Penetração para feixes de cadeia com `radius == 0` (**[Amprex](https://wfsim.app/weapons/Amprex)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Larkspur](https://wfsim.app/weapons/Larkspur)**).
> * **Alcance do feixe ≠ alcance da cadeia**: **Sinister Reach** / **Ruinous Extension** estendem apenas o comprimento do feixe principal (e dos tentáculos da **[Ocucor](https://wfsim.app/weapons/Ocucor)**); **Firestorm** amplia apenas esferas terminais. Nenhum dos dois aumenta a distância dos saltos da cadeia.

## Fórmulas Principais

| Mecânica | Fórmula / Constante | Escopo e Exceções |
| --- | --- | --- |
| **Taxa de Tiques e Munição** | `Tiques/s = Cadência de Tiro` · `0.5 munição/tique` | `1.0/tique` em todas as barras Encarnadas, **[Ignis](https://wfsim.app/weapons/Ignis)** base, **[Atomos](https://wfsim.app/weapons/Atomos)**, **[Nukor](https://wfsim.app/weapons/Nukor)** base, **[Verglas](https://wfsim.app/weapons/Verglas)**, Disparo Alt. de **[Basmu](https://wfsim.app/weapons/Basmu)** / **[Athodai](https://wfsim.app/weapons/Athodai)** |
| **Fração de Aquecimento do Tique `k`** | `R(k) = Floor + (1 - Floor) × min(1, k ÷ (FR × T_rise))` | Padrão `Floor = 0.20`, `T_rise = 0.6 s`; `Floor = 1.0` ignora aquecimento (**[Furis](https://wfsim.app/weapons/Furis) Encarnado**, **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) Secundária**, **[Onos](https://wfsim.app/weapons/Onos) Encarnado**) |
| **Retenção e Decaimento** | Mantém `0.8 s` após pausa → decaimento linear até `0` em `1.2 s` (`2.0 s` no total) | Relógio independente por inimigo; disparar durante o decaimento aciona reinício quente |
| **Tiro Múltiplo Fundido** | Direto `× M` · Status `× M` · Crítico `1×` → **DoT `× M²`** | Apenas feixes externos na **[Phantasma](https://wfsim.app/weapons/Phantasma)** / **[Phage](https://wfsim.app/weapons/Phage)**: `1 + (B - 1) × (1 + MS)` |
| **Trava de Penetração** | `radius > 0` ⇒ profundidade de Penetração travada em `0` | Perfuração infinita de corpos (**[Ignis](https://wfsim.app/weapons/Ignis)**, **[Phantasma](https://wfsim.app/weapons/Phantasma)**, **[Cortege](https://wfsim.app/weapons/Cortege)**, **[Onos](https://wfsim.app/weapons/Onos)**, Disparo Alt. da **[Athodai](https://wfsim.app/weapons/Athodai)**) é uma flag separada |

---

## 1. Como Funciona um Tique de Feixe

Uma **arma de feixe** (disparo `Contínuo`) não dispara projéteis discretos. Enquanto você segura o gatilho, ela resolve um tique de dano a cada `1 ÷ Cadência de Tiro` segundos e funde todos os feixes de Tiro Múltiplo rolados que atingem o mesmo alvo em um único tique.

```text
Hold Trigger (1 tick every 1/FR s)
  -> Advance target ramp clock (+1/FR s), roll integer multishot M
  -> Merge M beams into 1 tick:
       * Direct damage  x M x Ramp
       * Status chance  x M  (can proc >1 stack/tick)
       * Crit chance    x 1  (single crit roll for the tick)
       * DoT base       x M x Ramp  --> Expected DoT scales as M^2
```

### Cadência de Tiro e Economia de Munição

* **Tiques por segundo** equivalem à **Cadência de Tiro** modificada.
* **Tiques por carregador** = `Capacidade do Carregador ÷ Munição por Tique` (`0.5` na maioria dos feixes; `1.0` nas exceções).
* **Acertos secundários são gratuitos**: cadeias, esferas terminais e feixes com trava automática consomem **0 munição extra**.
* **Exceções de 1.0 munição/tique**: **[Ignis](https://wfsim.app/weapons/Ignis)** base (**[Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)** usa `0.5`), **[Atomos](https://wfsim.app/weapons/Atomos)**, **[Nukor](https://wfsim.app/weapons/Nukor)** base, **[Basmu](https://wfsim.app/weapons/Basmu)** (Disparo Alternativo), **[Athodai](https://wfsim.app/weapons/Athodai) / [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)** (Disparo Alternativo), **[Verglas](https://wfsim.app/weapons/Verglas) / [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)** de Sentinela e **todas as barras de carga de feixes Encarnados**.

#### Exemplo Resolvido: Duração do Carregador e da Carga Encarnada

* **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)** (`0.5` munição/tique): carregador `90` ÷ `0.5` = `180` tiques ÷ `12` de Cadência = **`15.0 s`** de disparo contínuo.
* **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)** (`1.0` munição/tique): carregador `80` ÷ `12` de Cadência = **`6.67 s`** (e não `13.33 s`).
* **[Torid](https://wfsim.app/weapons/Torid) (Encarnado)** (`1.0` carga/tique): carga `170` ÷ `8` de Cadência = **`21.25 s`**. Barras de carga Encarnadas ignoram Capacidade do Carregador e Eficiência de Munição (por exemplo, a parte de eficiência de munição de **Ponto Crucial (Armas Primárias)** não se aplica, embora seu bônus de Chance de Status continue valendo).


### Tiro Múltiplo Fundido e DoTs de Status Quadráticos (`M²`)

Em um rifle comum, `3.0` de Tiro Múltiplo dispara 3 projéteis separados que rolam crítico e status de forma independente. Em um feixe atingindo um alvo, o número inteiro rolado de Tiro Múltiplo `M` (por exemplo, `2.8` rola `M = 2` em 20% das vezes e `M = 3` em 80% das vezes) **se funde em um único tique**:

| Atributo no Alvo | Rifle Padrão (`M` projéteis) | Arma de Feixe (1 tique fundido) |
| --- | :---: | :---: |
| **Dano Direto** | `M` acertos × `1×` dano = **`M×`** | `1` acerto × `M×` dano = **`M×`** |
| **Procs de Status / Tique** | `M` rolagens × `SC` = **`M×`** | `1` tique × `(M × SC)` = **`M×`** (`>100%` múltiplos procs) |
| **Dano Base por Acúmulo de DoT** | `1×` base de um projétil | **`M×` base fundida** |
| **DPS Esperado de DoT (Ígneo/Tóxico/Elétrico/Gasoso/Cortante)** | **`M×`** | **`M²`** (`×M` procs × `×M` base) |
| **Rolagens Críticas** | `M` rolagens independentes | **1 rolagem** para o tique inteiro (mesma média, maior variância) |

**Duas exceções críticas de Tiro Múltiplo:**
1. **Escopetas com feixe central (**[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, **[Phage](https://wfsim.app/weapons/Phage)**)**: O Tiro Múltiplo escala **apenas os feixes externos**, mantendo 1 feixe central fixo:
   ```text
   Feixes Reais = (Feixes Base - 1) × (1 + Bônus de Tiro Múltiplo) + 1
   ```
2. **Acertos na borda da esfera ignoram Tiro Múltiplo**: Acertos diretos do feixe principal, acertos de Penetração, cadeias originadas de acertos diretos, feixes com trava automática e cadeias da **[Boar](https://wfsim.app/weapons/Boar) Encarnado** e tentáculos da **[Ocucor](https://wfsim.app/weapons/Ocucor)** escalam com Tiro Múltiplo. Alvos não diretos atingidos dentro de uma **esfera de dano terminal (`radius > 0`)** — e quaisquer cadeias geradas por eles — **não** escalam com Tiro Múltiplo (apenas `1×`).

> [!BUILD]
> Tiro Múltiplo é o atributo isolado de maior valor em qualquer arma de feixe focada em DoT, pois eleva o DPS de status ao quadrado (`M²`). Mesmo na **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, `+120%` de Tiro Múltiplo salta de `6` para `12` feixes (`2×`) — o que ainda **quadruplica (`4×`)** o DPS Ígneo com aquecimento máximo.

#### Provas Resolvidas: Escala M² de Ígneo, Hunter Munitions e Matemática do Feixe Central

**1. DoT Ígneo de Rifle vs. Feixe (`100` base, `+100% Ígneo`, `30%` status, `M = 3`)**
* **Rifle**: `3 × 30% = 0.9` procs × `100` dano por tique (`100 × 0.5 × 2.0`) = **`90`** tique Ígneo esperado (`3×`).
* **Feixe**: `90%` status fundido (`0.9` procs) × `300` dano por tique (`300 × 0.5 × 2.0`) = **`270`** tique Ígneo esperado (**`9×` — 3× maior que o rifle**).

**2. Mods de proc forçado (Hunter Munitions, Internal Bleeding) com 100% crítico, `M = 3`, `30%` Cortante**
* **Rifle**: `3` rolagens × `30%` = `0.9` acúmulos × `100` base = **`90`**.
* **Feixe**: `1` rolagem fundida × `30%` = `0.3` acúmulos × `300` base fundida = **`90`**.
* O DPS esperado é **idêntico** — feixes simplesmente geram menos acúmulos Cortantes, porém 3× maiores.

**3. Feixe central com escala apenas nos externos com `+120%` de Tiro Múltiplo (`2.2×`)**
* **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (5 externos + 1 central): `5 × 2.2 + 1 =` **`12.0` feixes** (e não `13.2`).
* **[Phage](https://wfsim.app/weapons/Phage)** (6 externos + 1 central): `6 × 2.2 + 1 =` **`14.2` feixes** (e não `15.4`).


### Fórmulas Exatas de Dano Direto e DoT por Tique

```text
Tique Direto = Dano Modificado de 1 Feixe × M × Ramp × Crit × Parte × Facção × Final × Armadura/Res

Tique de DoT = Dano Base de 1 Feixe × M × Ramp × Crit × Parte × Facção
             × CoefStatus × (1 + ElementoCorrespondente%) × Facção × (1 + DanoDeStatus%)
```

| Termo | Significado |
| --- | --- |
| `Dano Base de 1 Feixe` | Dano base da arma × apenas mods de dano base (sem mods elementais) |
| `M` | Tiro Múltiplo inteiro rolado naquele tique |
| `Ramp` | Multiplicador de aquecimento atual do alvo (`Floor` até `1.0`), **fixado permanentemente** em cada acúmulo de DoT |
| `Crit` | `1 + TierCrítico × (DanoCrítico - 1)` (críticos na cabeça dobram o dano crítico: `1 + k × (2×CD - 1)`) |
| `CoefStatus` | `0.35` para Cortante · `0.50` para Ígneo, Tóxico, Elétrico e Gasoso (`ElementoCorrespondente% = 0` para Cortante) |
| `Facção` | `1 + ModDeFacção + Rugido Fortificante` — entra **duas vezes (`F²`)** nos tiques de DoT |

---

## 2. Ciclo de Vida do Aquecimento de Dano

O aquecimento de dano não é uma simples barra de "20% → 100%". Ele é uma **máquina de estados de 5 estágios rastreada de forma independente em cada inimigo**:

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


### Estágio 1: Por Que o Tique 1 Escala com Cadência de Tiro (Pré-Avanço)

Quando um feixe toca um alvo novo, o primeiro tique aguarda `1 ÷ Cadência de Tiro` segundos — e o motor **avança o relógio de aquecimento em `1 ÷ Cadência de Tiro` antes de resolver o Tique 1**:

```text
Progresso de Aquecimento do Tique k     = min(1, k ÷ (Cadência de Tiro × T_rise))
Multiplicador de Aquecimento do Tique k = Floor + (1 - Floor) × min(1, k ÷ (Cadência de Tiro × T_rise))
```

Aumentar a Cadência de Tiro reduz a *porcentagem* do Tique 1 apenas porque o Tique 1 acerta mais cedo (`0.066 s` vs `0.156 s`). Ao longo de toda a janela de aquecimento de `0.6 s`, uma Cadência de Tiro maior ainda acerta mais tiques e causa mais dano total.

#### Exemplos Resolvidos: Primeiro Tique da Torid Encarnado e da Phantasma Prime

**[Torid](https://wfsim.app/weapons/Torid) (Encarnado)** (`Floor = 20%`, `T_rise = 0.6 s`):
* **`6.4` Cadência** (intervalo `0.156 s`): `1 ÷ (6.4 × 0.6) = 26.04%` de progresso → Tique 1 = **`40.8%`**.
* **`8.0` Cadência** (base, `0.125 s`): Tique 1 **`36.7%`** → Tique 2 **`53.3%`** → Tique 3 **`70.0%`** → Tique 4 **`86.7%`** → Tique 5 (`0.625 s`) **`100.0%`**.
* **`15.2` Cadência** (`+90%` Cadência, `0.066 s`): `1 ÷ (15.2 × 0.6) = 10.96%` de progresso → Tique 1 = **`28.8%`** (máximo no Tique 10 em `0.658 s`).

**[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (`Floor = 2%`, `T_rise = 0.6 s`):
* Base **`12` Cadência**: `1 ÷ 7.2 = 13.89%` → Tique 1 = `2% + 98% × 13.89% =` **`15.61%`** (explicando o frequentemente citado "~15% no tique inicial").
* Modificada **`24` Cadência**: `1 ÷ 14.4 = 6.94%` → Tique 1 = **`8.81%`**.


### Estágio 2: Fixação (Snapshot) de DoTs de Status

Todo acúmulo Ígneo, Tóxico, Elétrico, Gasoso ou Cortante aplicado durante o aquecimento **trava permanentemente o multiplicador de aquecimento daquele tique** em seu dano base. Atingir 100% de aquecimento depois nunca melhora os acúmulos anteriores.

#### Exemplo Resolvido: Phantasma Prime Acumulando Ígneo Durante a Janela de Aquecimento

Base `12` de Cadência, piso de `2%`, `90` de dano base total, `+90%` Ígneo:
* Tique 1 (`0.083 s`, **`15.6%`**) → base do acúmulo `14.05`
* Tique 2 (`0.167 s`, **`29.2%`**) → base do acúmulo `26.30`
* Tique 4 (`0.333 s`, **`56.4%`**) → base do acúmulo `50.80`
* Tique 7 (`0.583 s`, **`97.3%`**) → base do acúmulo `87.55`
* Tique 8+ (`0.667 s`, **`100.0%`**) → base do acúmulo `90.00`

Resultado: os primeiros 10 acúmulos Ígneos aplicados a frio causam **`669–690`** por tique no total (bem abaixo dos `855` em aquecimento máximo), enquanto os *próximos* 10 acúmulos aplicados a 100% adicionam os **`+855`** completos (`687 → 1,542`).


### Estágios 3 e 4: Retenção de Graça, Decaimento e Reinício Quente

Quando o disparo para (recarregar, esquivar, trocar a mira), o relógio do alvo verifica o **intervalo ocioso**:

```text
idle = Tempo do Acerto Atual - Tempo do Último Acerto - (1 ÷ Cadência de Tiro)

Se idle ≤ Atraso de Graça (padrão 0.8 s):
    progresso inalterado → 100% preservado (zero decaimento)

Se idle > Atraso de Graça:
    duracao_decaimento = T_rise × Divisor de Decaimento  (padrão 0.6 × 2 = 1.2 s; 2.0 s totais com atraso)
    progresso = max(0, progresso_anterior - (idle - Atraso de Graça) ÷ duracao_decaimento)
```

Retomar o disparo no meio do decaimento aciona um **reinício quente** a partir do progresso restante (mais um pré-avanço de `1 ÷ FR`):
* **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) (recarga de `0.5 s`)**: `idle ≈ 0.5 s ≤ 0.8 s` → retoma em **100% de aquecimento sem nenhuma perda**.
* **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion) (recarga de `2.0 s`)**: `idle ≈ 2.0 s` esgota tanto o atraso de `0.8 s` quanto o decaimento de `1.2 s` → reseta a frio para **`31.1%`**.

### Estágio 5: Relógios por Alvo em Multidões

1. **Um relógio por inimigo**: Cada inimigo mantém seu próprio temporizador de aquecimento (as raras exceções **[Tazicor](https://wfsim.app/weapons/Tazicor)** e Disparo Alt. da **[Panthera](https://wfsim.app/weapons/Panthera)** compartilham um único relógio global do feixe).
2. **Todas as partes do acerto compartilham o relógio daquele inimigo**: Feixe principal, esfera terminal, Penetração e cadeias avançam o mesmo temporizador no Inimigo X.
3. **Cadeias simultâneas avançam o relógio apenas uma vez**: Mesmo se 3 origens de cadeia atingirem o Inimigo B no mesmo tique, o Inimigo B avança apenas um passo de `1 ÷ FR` — nunca 3×.
4. **A morte destrói o relógio**: Inimigos recém-surgidos sempre começam a frio em `progresso = 0`.

#### Linha do Tempo Resolvida: Combate da Torid Encarnado com 4 Inimigos (Reinício Quente vs. Reset a Frio)

**Configuração**: **[Torid](https://wfsim.app/weapons/Torid) (Encarnado)** a `8` de Cadência (`0.125 s/tique`, `+20.83%` de progresso/tique), piso `20%`, subida `0.6 s`, atraso `0.8 s`, decaimento `1.2 s`.
**Alvos**: **A** (direto principal) · **B** (`2 m` de distância, dentro da esfera de `2.3 m` + atingido pela cadeia de `75%` de A) · **C** (`5 m`, atingido pela cadeia de `75%` de B) · **D** (`12 m`, entra no alcance do 2º salto de `56.25%` de B em `t = 0.750 s`).

| Tempo e Evento | Inimigo A (Direto) | Inimigo B (Esfera + Cadeia) | Inimigo C (Cadeia 75%) | Inimigo D (Chegada Tardia) |
| --- | --- | --- | --- | --- |
| **`0.125 s` (Tique 1)** Início do disparo em A | `20.8%` prog → **36.7%** | Acerto duplo avança **uma vez** → **36.7%** (cadeia `27.5%`) | `20.8%` prog → **36.7%** (`27.5%`) | Não atingido |
| **`0.625 s` (Tique 5)** Fogo sustentado | **100.0%** | **100.0%** | **100.0%** | Não atingido |
| **`0.750 s` (Tique 6)** A morre; mira vai para B; D entra | **Morto** (novo alvo começa frio) | Vira alvo principal; **mantém 100.0%** | Mantém **100.0%** (`75.0%`) | Início a frio → **36.7%** (`20.6%`) |
| **`1.250 s` (pausa de `0.5 s`)** `idle = 0.375 s ≤ 0.8 s` | — | **Zero decaimento → 100.0%** | **Zero decaimento → 100.0%** | Zero decaimento → `41.7%` prog → **53.3%** |
| **`2.750 s` (pausa de `1.5 s`)** `-47.9%` decaimento de prog | — | `52.1% + 20.8%` → **Quente 78.3%** | **Quente 78.3%** | `0% + 20.8%` → **Frio 36.7%** |

Após exatamente a mesma pausa de `1.5 s`, os Inimigos B e C (já totalmente aquecidos) recuperam em **78.3%** (voltando a 100% em 2 tiques), enquanto o Inimigo D (que só tinha 2 tiques) zera de volta para **36.7%**.


### Pisos de Aquecimento Entre Armas de Feixe

| Piso Base | Armas Representativas | Parâmetros Especiais da Curva (Padrão: `0.6 s` subida / `0.8 s` retenção / `1.2 s` decaimento) |
| :---: | --- | --- |
| **100% (Sem Aquecimento)** | **[Furis](https://wfsim.app/weapons/Furis) / [Furis-MK1](https://wfsim.app/weapons/MK1-Furis) (Encarnado)**, **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Secundária)**, **[Onos](https://wfsim.app/weapons/Onos) (Encarnado)** | Dano completo de 100% já a partir do Tique 1 |
| **2%** | **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** | Base `12` Cadência → **15.6%** Tique 1 · `24` Cadência → **8.8%** Tique 1 |
| **10%** | **[Panthera](https://wfsim.app/weapons/Panthera) / [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime) (Disparo Alt.)** | `0.8 s` subida, `0 s` atraso, relógio compartilhado do feixe |
| **20%** | **[Torid](https://wfsim.app/weapons/Torid) (Encarnado)**, **[Boar](https://wfsim.app/weapons/Boar) (Encarnado)**, **[Amprex](https://wfsim.app/weapons/Amprex)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Nukor](https://wfsim.app/weapons/Nukor)**, **[Spectra](https://wfsim.app/weapons/Spectra) / [Spectra Vandalizada](https://wfsim.app/weapons/Spectra_Vandal)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Ignis](https://wfsim.app/weapons/Ignis) / [Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)**, **[Ocucor](https://wfsim.app/weapons/Ocucor)**, **[Athodai](https://wfsim.app/weapons/Athodai) / Prime (Disparo Alt.)**, **[Larkspur](https://wfsim.app/weapons/Larkspur) / Prime**, **[Verglas](https://wfsim.app/weapons/Verglas) / Prime** | Disparo Alt. da **[Basmu](https://wfsim.app/weapons/Basmu)** usa `0.5 s` de subida (`1.0 s` decaimento); **[Tazicor](https://wfsim.app/weapons/Tazicor)** usa relógio compartilhado do feixe |
| **30%** | **[Embolista](https://wfsim.app/weapons/Embolist)** | Curva padrão de `0.6 s` |
| **40%** | **[Enkaus](https://wfsim.app/weapons/Enkaus)** | Curva padrão de `0.6 s` |
| **50%** | **[Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta)** | **`1.0 s` subida**, **`2.0 s` retenção de graça**, **`2.0 s` decaimento** |
| **60% / 80%** | **[Convectrix](https://wfsim.app/weapons/Convectrix)** (Primário `60%` / Disparo Alt. `80%`) | Curva padrão de `0.6 s` |
| **70%** | **[Phage](https://wfsim.app/weapons/Phage)** | Maior piso entre feixes que ainda possuem aquecimento |

> [!BUILD]
> Contra hordas que morrem em 1–2 tiques, feixes de piso baixo passam a maior parte do tempo abaixo de 100% — o que faz a **[Furis](https://wfsim.app/weapons/Furis) (Encarnado)** (piso de `100%`) e a **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** de recarga rápida (`0.5 s ≤ 0.8 s` de retenção de graça) superarem dramaticamente o DPS de planilha.

---

## 3. Alcance, Penetração e Alvo de Cadeias

### Corte Seco de Alcance e Queda Rara por Distância
* Quase todo feixe causa **100% de dano** até o alcance máximo e cai imediatamente para **0** além dele.
* **Feixes raros com queda de dano por distância**: **[Furis](https://wfsim.app/weapons/Furis) (Encarnado)** (queda linear em `10–16 m`), **[Catabolista](https://wfsim.app/weapons/Catabolyst) / [Catabolista Coda](https://wfsim.app/weapons/Coda_Catabolyst)** (`9–19 m` caindo até ~`2%`).
* **Sinister Reach / Ruinous Extension** estendem apenas o comprimento do feixe principal (e dos tentáculos da **[Ocucor](https://wfsim.app/weapons/Ocucor)**) — **nunca a distância de salto da cadeia**.

### As Duas Regras Separadas de Penetração

| Mecanismo | Como Funciona | Armas Afetadas |
| --- | --- | --- |
| **Trava de Raio Terminal (`radius > 0`)** | Trava a profundidade de Penetração em **`0`** — anulando tanto a Penetração inata quanto a de mods. | **[Torid](https://wfsim.app/weapons/Torid) (Encarnado)**, **[Ignis](https://wfsim.app/weapons/Ignis) / [Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)**, **[Glaxion Vandalizada](https://wfsim.app/weapons/Glaxion_Vandal)**, **[Gaze](https://wfsim.app/weapons/gaze_primary) (Primária)**, **[Catabolista](https://wfsim.app/weapons/Catabolyst) / Coda**, **[Embolista](https://wfsim.app/weapons/Embolist)**, **[Cortege](https://wfsim.app/weapons/Cortege)**. (**[Boar](https://wfsim.app/weapons/Boar) Encarnado** também desabilita Penetração.) |
| **Perfuração Infinita Inata de Corpos** | Flag separada de ignorar colisão que atravessa corpos ilimitados sem usar profundidade de Penetração (ainda para em paredes, salvo `radius == 0` com Penetração de terreno). | **[Ignis](https://wfsim.app/weapons/Ignis) / [Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)**, **[Cortege](https://wfsim.app/weapons/Cortege)**, **[Phantasma](https://wfsim.app/weapons/Phantasma) / Prime**, **[Onos](https://wfsim.app/weapons/Onos) (Encarnado)**, **[Athodai](https://wfsim.app/weapons/Athodai) / Prime (Disparo Alt.)** (`+2 m` Penetração de terreno). |
| **Encadeamento Multi-Origem por Penetração (`radius == 0`)** | Torsos humanoides têm ~`0.5 m` de espessura. Cada inimigo perfurado conta como **acerto direto** (recebe Tiro Múltiplo, pode dar Acerto na Cabeça) e **gera seu próprio conjunto completo de cadeias**. | **[Amprex](https://wfsim.app/weapons/Amprex)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Larkspur](https://wfsim.app/weapons/Larkspur) / Prime**. |

### Limite de Acerto na Cabeça
**Apenas acertos diretos do feixe principal (incluindo Penetração) podem causar Acerto na Cabeça** (o Disparo Alt. da **[Athodai](https://wfsim.app/weapons/Athodai) / Prime** é travado em `1×`). Esferas terminais, cadeias, feixes secundários de trava automática e tentáculos de abate sempre travam no corpo.

### Regras de Busca de Caminho da Cadeia
1. **Ignora terreno e linha de visão**: verifica apenas a distância 3D entre inimigos contra o alcance de salto.
2. **Alvos novos primeiro, depois os mais próximos**: quando várias origens encadeiam no mesmo tique, cada cadeia prefere inimigos ainda não atingidos por nenhuma cadeia naquele tique (mais próximo primeiro); somente se não restar nenhum no alcance ela pode atingir novamente um inimigo já acertado.
3. **Uma cadeia nunca dobra de volta**: acertos repetidos no mesmo alvo só podem vir de **origens diferentes**.
4. **Posições estáticas são determinísticas**.

> [!BUILD]
> Nunca equipe Penetração na **[Torid](https://wfsim.app/weapons/Torid) (Encarnado)**, **[Boar](https://wfsim.app/weapons/Boar) (Encarnado)** ou **[Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)** — isso adiciona zero origens de cadeia. Por outro lado, **+2.2 m de Penetração** na **[Amprex](https://wfsim.app/weapons/Amprex)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** ou **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** pode triplicar o dano total em multidões ao criar 3 origens independentes de cadeia em acerto direto atravessando inimigos enfileirados.

---

## 4. Os 6 Arquétipos de Feixe

| Tipo | Mecânica de Propagação | Tiro Múltiplo Secundário? | Acerto na Cabeça? | Mods de Penetração? | Armas Representativas |
| --- | --- | :---: | :---: | :---: | --- |
| **1. Direto / Largo** | Feixe único (alguns com varredura larga ou perfuração de corpos) | Apenas principal | Apenas principal | Sim | **[Furis](https://wfsim.app/weapons/Furis) (Encarnado)**, **[Synapse](https://wfsim.app/weapons/Synapse)**, **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**, **[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime) (Alt)** |
| **2. Multifeixe Inato** | `2–7` feixes fundidos em um alvo | Completo (2A) / Só externos (2B) | Apenas principal | Sim | **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, **[Phage](https://wfsim.app/weapons/Phage)**, **[Convectrix](https://wfsim.app/weapons/Convectrix)**, **[Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta)**, **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Secundária)** |
| **3. Esfera Terminal** | Esfera `radius > 0` no ponto de contato | **Não** (borda da esfera `1×`) | Apenas principal | **Não** (`0`) | **[Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)**, **[Glaxion Vandalizada](https://wfsim.app/weapons/Glaxion_Vandal)**, **[Gaze](https://wfsim.app/weapons/gaze_primary) (Primária)**, **[Catabolista](https://wfsim.app/weapons/Catabolyst)**, **[Embolista](https://wfsim.app/weapons/Embolist)** |
| **4. Encadeamento** | Geométrico (4A), Razão Fixa (4B) ou Bifurcação em Leque (4C) | **Sim** (de origens diretas) | Apenas principal | **Sim** | **[Amprex](https://wfsim.app/weapons/Amprex)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)**, **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Primária)** |
| **5. Híbrido Multi-Origem** | Esfera + Cadeias (5A) ou Trava Automática + Cadeias (5B) | Direto/Trava: **Sim** · Borda da esfera: **Não** | Apenas retículo | **Não** | **[Torid](https://wfsim.app/weapons/Torid) (Encarnado)**, **[Boar Prime](https://wfsim.app/weapons/Boar_Prime) (Encarnado)** |
| **6. Tentáculos de Abate** | Abates geram feixes independentes de 100% | **Sim** | Apenas principal | Sim | **[Ocucor](https://wfsim.app/weapons/Ocucor)** |

### Tipo 1: Feixes Diretos e Largos
* **Primária**: **[Synapse](https://wfsim.app/weapons/Synapse) / [Synapse Coda](https://wfsim.app/weapons/Coda_Synapse)**, **[Rifle de Fluxo](https://wfsim.app/weapons/Flux_Rifle)**, **[Glaxion](https://wfsim.app/weapons/Glaxion)** base, **[Enkaus](https://wfsim.app/weapons/Enkaus)**
* **Secundária**: **[Furis](https://wfsim.app/weapons/Furis) / [Furis-MK1](https://wfsim.app/weapons/MK1-Furis) (Encarnado)** (varredura de `0.48 m` na [Furis](https://wfsim.app/weapons/Furis), raio fino na MK1, queda de `10–16 m`, **sem aquecimento**), **[Athodai](https://wfsim.app/weapons/Athodai) / [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime) (Disparo Alt.)** (descarga de carregador larga de `1.6 m` / `4.0 m`, `2 m` de Penetração de terreno + perfuração infinita de corpos, cabeça `1×`), **[Gammacor](https://wfsim.app/weapons/Gammacor) / [Gammacor Synoid](https://wfsim.app/weapons/Synoid_Gammacor)**, **[Spectra](https://wfsim.app/weapons/Spectra) / [Spectra Vandalizada](https://wfsim.app/weapons/Spectra_Vandal)**, **[Cycron](https://wfsim.app/weapons/Cycron)** base (bateria), **[Nukor](https://wfsim.app/weapons/Nukor)** base
* **Sentinela / Arch-Arma**: **[Verglas](https://wfsim.app/weapons/Verglas) / [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**, **[Artax](https://wfsim.app/weapons/Artax)**, **[Cortege](https://wfsim.app/weapons/Cortege)** (perfuração infinita de corpos)

### Tipo 2: Armas Multifeixe Inatas Fundidas
* **2A · Escala em Todos os Feixes**: **[Quanta](https://wfsim.app/weapons/Quanta) / [Quanta Vandalizada](https://wfsim.app/weapons/Quanta_Vandal) / [Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta)** (`2` feixes, `50 m` de alcance), **[Convectrix](https://wfsim.app/weapons/Convectrix)** (`2` feixes Cortantes, piso `60% / 80%`, `45%` status), **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Kitgun Secundária)** (`5` tentáculos com busca automática, `1 m` de Penetração, **sem aquecimento**; divide o orçamento base de status entre os 5 tentáculos — ex.: `39% → 7.8%` cada; Tiro Múltiplo adicionado não dilui o status por tentáculo).
* **2B · Exceção do Feixe Central (Só Externos)**: **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (`5` externos + `1` central = `6`, perfuração infinita de corpos, piso `2%`), **[Phage](https://wfsim.app/weapons/Phage)** (`6` externos + `1` central = `7`, Viral inato, piso `70%`).

### Tipo 3: Feixes de Esfera de Dano Terminal
Gera uma zona esférica (`radius > 0`) no impacto ou no alcance máximo: não é uma explosão separada, não tem queda radial, o alvo direto é atingido uma vez, alvos na borda da esfera não recebem **Tiro Múltiplo nem Acerto na Cabeça**, a Penetração fica travada em **`0`**, escala com **Firestorm / Primed Firestorm**, e **Compressão Primária tem 0% de efeito**.
* **Armas**: **[Ignis](https://wfsim.app/weapons/Ignis) / [Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)** (esfera de `3.0 m` + perfuração infinita de corpos), **[Glaxion Vandalizada](https://wfsim.app/weapons/Glaxion_Vandal)** (`2.0 m`), **[Gaze](https://wfsim.app/weapons/gaze_primary) (Primária)** (`3.0 m`), **[Catabolista](https://wfsim.app/weapons/Catabolyst) / [Catabolista Coda](https://wfsim.app/weapons/Coda_Catabolyst)** (`0.7 m` + queda acentuada + granada na recarga), **[Embolista](https://wfsim.app/weapons/Embolist)** (`1.0 m`, piso `30%`).

### Tipo 4: Feixes de Encadeamento

| Subtipo | Regra de Cadeia | Armas e Parâmetros Exatos |
| --- | --- | --- |
| **4A · Serial Geométrico** | Salto `k` causa `decay^k` da origem | **[Amprex](https://wfsim.app/weapons/Amprex)** (`3` saltos / `10 m` / `50%`: `50→25→12.5%`) · **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)** (`3` / `8 m` / `50%`) · **[Atomos](https://wfsim.app/weapons/Atomos)** (`3` / `7 m` / `75%`) · **[Larkspur](https://wfsim.app/weapons/Larkspur) / Prime** (`3` / `6 m` / `80%`; `30 m` em Archwing) · **[Gaze](https://wfsim.app/weapons/gaze_primary) (Secundária)** (`2` / `5 m` / `20%`, `1 m` PT) · **[Basmu](https://wfsim.app/weapons/Basmu) Alt** (`2` feixes + `5` / `7 m` / `50%`) · **[Tazicor](https://wfsim.app/weapons/Tazicor)** (`3` / `5 m`) |
| **4B · Serial de Razão Fixa** | Cada salto causa um **% fixo** (sem decaimento composto) | **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** (`2` saltos / `9 m` / fixo **`50%`** cada) · **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** (`2` saltos / `8 m` / fixo **`60%`** cada, `1 m` PT inata + bateria) |
| **4C · Bifurcação em Leque** | Bifurca simultaneamente a partir do alvo primário | **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Kitgun Primária)** (`3` bifurcações simultâneas em `6 m`, cada uma fixa em **`70%`**) |

### Tipo 5: Encadeamento Híbrido Multi-Origem
* **5A · Esfera + Cadeias**: **[Torid](https://wfsim.app/weapons/Torid) (Encarnado)** — todo inimigo dentro da esfera terminal de `2.3 m` gera sua própria cadeia independente de 5 saltos.
* **5B · Trava Automática + Cadeias**: **[Boar](https://wfsim.app/weapons/Boar) / [Boar Prime](https://wfsim.app/weapons/Boar_Prime) (Encarnado)** — trava em até **3 alvos** dentro de `10°`, cada um encadeando **2 saltos** (`10 m`, `80%` geométrico) para até **9 alvos/tique**.

### Tipo 6: Feixes Independentes Gerados por Abate
* **[Ocucor](https://wfsim.app/weapons/Ocucor)**: Cada abate válido gera um **tentáculo de energia 100% independente** (até `4`, aquisição de `40°` / retenção de `60°`, `20 m` de alcance, escala com **Ruinous Extension** e Tiro Múltiplo, não causa Acerto na Cabeça; desaparece ao recarregar ou zerar o carregador). Contra um alvo único, os tentáculos curvados são puramente visuais (**0 dano extra, 0 status extra**).

> [!NOTE] Armas de Disparo Contínuo Atípicas
> A **[Onos](https://wfsim.app/weapons/Onos) (Encarnado)** dispara continuamente projéteis físicos (`5 m` de Penetração + perfuração infinita de corpos, sem aquecimento). O Disparo Alt. da **[Panthera](https://wfsim.app/weapons/Panthera) / [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime)** projeta uma lâmina de serra flutuante (piso de `10%`, subida de `0.8 s`, relógio compartilhado do feixe). Nenhuma das duas segue regras padrão de cadeia ou esfera de feixes.

---

## 5. Análises Detalhadas das Armas Principais

### Torid (Encarnado) — Geometria Esfera × Cadeia e GunCO Oposto

* **Forma Base (Granada + Nuvem)**: `100` Tóxico no acerto direto + nuvem de `3 m` (`40` Tóxico/s × `10 s`); múltiplas granadas **empilham nuvens independentes**. **5 acertos diretos** enchem a barra Encarnada de `170` (`34`/acerto; projéteis de Tiro Múltiplo contam; nuvens não; não precisa de Acerto na Cabeça).
* **Forma Encarnada (Feixe)**: `51` Tóxico · `29%` CC · `3.1×` CD · `39%` SC · `8` Cadência · `1.0` carga/tique (barra de `21.25 s`) · `37 m` alcance · piso de `20%` (**`36.7%`** Tique 1 a `8` de Cadência) · Penetração **desabilitada**.
* **Cinco Peculiaridades Principais**:
  1. **Regras opostas de GunCO**: A Forma Base (granada + nuvem) é **multiplicativa** e **inclui a base plana da Evo II**. O feixe Encarnado é **aditivo** e **exclui a base plana da Evo II** (cortando pela metade o ganho % do GunCO no painel pós-Evo).
  2. **Evo II Plentiful Mayhem**: Escala o Tiro Múltiplo bônus em `1.6×` (`3.3` MS no painel → `1 + 2.3 × 1.6 = 4.68` MS efetivo; ~`2.01×` DoT), enquanto consome ~`3.3` carga/tique (barra de ~`6.4 s`).
  3. **Penetração travada em `0`** pela trava da esfera de `2.3 m`.
  4. **Exclusões de mods**: Não pode equipar **Sinister Reach / Combustion Beam**; **Compressão Primária** funciona `100%` nas nuvens da Forma Base e **`0%`** no modo de feixe Encarnado.
  5. **Vantagens de carregador**: Evo II Final Fusillade (`+3` MS no último tiro) e Evo III Extended Volley (`+9` carregador) aplicam-se apenas à Forma Base.

#### Geometria e Matemática de GunCO Resolvidas para a Torid (Encarnado)

**1. Esfera de `2.3 m` × Cadeias Independentes de 5 Saltos (`7 m`, `75%` geométrico)**
Uma origem completa de 5 saltos soma `1 + 0.75 + 0.75² + 0.75³ + 0.75⁴ + 0.75⁵ =` **`3.288×`** (6 acertos). Usando `0.25 m` de raio do torso inimigo (`alcance = esfera + 0.25 m`):
* **Alvo único**: sempre `1` acerto (**`1.00×`**); mods de raio explosivo não fazem nada.
* **Grade `3×3` com espaçamento de `3.0 m` (sem mod de raio)**: alcance `2.55 m < 3.0 m` → **`1` origem** (`6` acertos, **`3.29×`**).
* **Mesma grade com Firestorm (`+24%`) / Primed Firestorm (`+44%`)**: alcance `3.10 m` / `3.56 m > 3.0 m` → captura **`4` origens** (`24` acertos, **`13.15×`** — ganho exato de **`4.00×`**). Em espaçamento de `2.34 m`, `+44%` atinge **`6` origens** (`36` acertos, **`19.73×`**).
* **Divisão de Tiro Múltiplo com `3×` MS**: Apenas 1 origem de acerto direto + seus 5 saltos (`6` acertos) recebem `3×` de Tiro Múltiplo (`9×` DoT); as 3 origens da borda da esfera + seus 15 saltos (`18` acertos) ficam em **`1×`**.

**2. GunCO aditivo excluindo Evo II Final Fusillade (`+51` base)**
O painel mostra `102` (`51 + 51`); crítico limpo (`3.1×`) = `316`. Com 1 acúmulo (`+40%`) e 1 tipo de status, o acerto mostra **`380`** = `(102 + 51 × 0.4) × 3.1` (e não `443` escalando `102`).


### Phantasma Prime — Piso de 2%, Recarga Quente e Feixe Central
* `6` feixes inatos (`5` externos + `1` central), `15` dano/feixe (`90` total), `22.2%` SC/feixe, `12` Cadência, `0.5` munição/tique (carregador `11` = `1.83 s`), **recarga de `0.5 s`**, perfuração infinita de corpos, **piso de `2%`**.
* Como `0.5 s ≤ 0.8 s` de atraso de graça, recarregar contra o mesmo alvo preserva **100% do aquecimento**; o aquecimento só cai para `15.6%` em um inimigo novo.

#### Passo a Passo Resolvido: Phantasma Prime +120% Tiro Múltiplo (Hell's Chamber)

1. **Tique 1 a `12` de Cadência**: `2% + 98% × (1 ÷ 7.2) =` **`15.61%`** → com `+90%` Ígneo, o proc Ígneo do Tique 1 bate **`13`** vs **`85.5`** em aquecimento máximo.
2. **Adicionando `+120%` de Tiro Múltiplo**: a escala apenas nos externos gera `5 × 2.2 + 1 =` **`12.0` feixes** (`2×` exato). O status do tique dobra para `266.4%`, o Ígneo/acúmulo em aquecimento máximo dobra para `171.0`, e o DPS Ígneo em aquecimento máximo salta **`4.0×`**.


### Nukor Kuva vs. Amprex — Cadeias Fixas vs. Geométricas e Penetração
* **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor) (Cadeia Fixa)**: `2` saltos / `9 m` / fixo **`50%`** cada → total em 3 alvos `100% + 50% + 50% =` **`200%`** (o Salto 2 nunca cai para `25%`), além de `5.0×` CD, `50%` SC e o status permanente oculto de **Micro-ondas** (conta para GunCO).
* **[Amprex](https://wfsim.app/weapons/Amprex) (Geométrica + Empilhamento de Penetração)**: `3` saltos / `10 m` / `50%` geométrico → total de 1 origem `100% + 50% + 25% + 12.5% =` **`187.5%`**. Com **`+2.2 m` de Penetração** atravessando 3 humanoides enfileirados (`0.5 m` cada), todos os 3 se tornam origens de cadeia em acerto direto → **`562.5%`** total (**[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** e **[Larkspur](https://wfsim.app/weapons/Larkspur) / Prime** seguem exatamente a mesma regra).

### Boar Prime (Encarnado) vs. Ocucor — Trava Automática vs. Tentáculos de Abate

| Dimensão | [Boar Prime](https://wfsim.app/weapons/Boar_Prime) (Encarnado) | [Ocucor](https://wfsim.app/weapons/Ocucor) |
| --- | --- | --- |
| **Ativação** | Imediata; zero abates necessários | `1` tentáculo por abate válido (máx. `4`); zera ao recarregar / esvaziar carregador |
| **Alvo Único** | Apenas `1` feixe principal | Apenas `1` feixe principal (tentáculos curvados são visuais — **`0` dano/status extra**) |
| **Múltiplos Alvos** | Trava `3` alvos (`10°`), cada um encadeia `2` saltos (`10 m`, `80%` geo) → até **`9` alvos** (pico de `7.32×`) | `4` tentáculos atingem **`5` alvos** (`40°`) a `100%` cada (sem cadeias) |
| **Tiro Múltiplo e Cabeça** | Todos os `3` feixes e cadeias escalam com MS; **apenas o alvo no retículo** dá Acerto na Cabeça | Todos os `4` tentáculos escalam com MS, **sem Acerto na Cabeça**; abates do feixe principal e de qualquer status geram tentáculos (abates diretos de tentáculos não) |
| **Penetração** | **Desabilitada** | Funciona no feixe principal |

### Ignis Quimérica vs. Vermisplicer (Primária / Secundária)
* **[Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)**: Perfuração infinita de corpos por `27 m` (corpos perfurados recebem Tiro Múltiplo) + esfera terminal de `3.0 m` sem queda de dano (`30 m` de alcance; borda ignora MS e Acerto na Cabeça); profundidade de Penetração travada em **`0`** pela trava de raio de `3 m` (não atravessa paredes; mods de Penetração não fazem nada).
* **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Primária)** (Tipo 4C): piso de `20%` (subida de `0.6 s`); bifurca em até `3` feixes a `70%` fixos dentro de `6 m`.
* **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Secundária)** (Tipo 2A): **Sem aquecimento (piso de `100%`)**, `5` tentáculos com busca automática + `1 m` de Penetração; divide o orçamento base de status entre os 5 tentáculos (`39% → 7.8%` cada; Tiro Múltiplo de mods não dilui o status por tentáculo).

---

## 6. Resumo Rápido das Principais Armas de Feixe

> [!NOTE]
> O **Tique 1 Base** usa `Floor + (1 - Floor) × min(1, 1 ÷ (FR Base × T_rise))` e varia dinamicamente com a Cadência de Tiro modificada.

| Arma | Tipo | FR Base | Mun./Tique | Piso → Tique 1 Base | Propagação em Área | Mods de PT? | Peculiaridade Principal |
| --- | --- | :---: | :---: | :---: | --- | :---: | --- |
| **[Torid](https://wfsim.app/weapons/Torid) (Encarnado)** | 5A | 8 | 1.0 (barra) | 20% → **36.7%** | Esfera `2.3 m`; cada inimigo encadeia 5 saltos (`7 m`, 75%) | **Não** | Esfera escala com Firestorm; GunCO aditivo exclui Evo II |
| **[Boar Prime](https://wfsim.app/weapons/Boar_Prime) (Encarnado)** | 5B | 8 | 1.0 (barra) | 20% → **36.7%** | Trava `10°` em 3, cada um encadeia 2 saltos (`10 m`, 80%) | **Não** | Todos os 3 feixes e cadeias recebem MS; só alvo do retículo dá cabeça |
| **[Ocucor](https://wfsim.app/weapons/Ocucor)** | 6 | 12 | 0.5 | 20% → **31.1%** | Até 4 × 100% tentáculos de abate (`40°`, `20 m`) | Sim | Tentáculos recebem MS, sem cabeça; zera ao recarregar/esvaziar |
| **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** | 2B | 12 | 0.5 | **2%** → **15.6%** | Perfuração infinita inata de corpos | Sim (paredes) | 5 externos + 1 central = 6 feixes; recarga `0.5 s` mantém 100% aquecimento |
| **[Phage](https://wfsim.app/weapons/Phage)** | 2B | 12 | 0.5 | **70%** → **74.2%** | Feixes convergem ao mirar | Sim | 6 externos + 1 central = 7 feixes; Viral inato; maior piso |
| **[Convectrix](https://wfsim.app/weapons/Convectrix)** | 2A | 12 / 16 | 0.5 | **60%/80%** → **65.6%/82.1%** | Nenhuma (`0.6 m` PT inata) | Sim | 2 feixes focados em Cortante, `45%` de status base |
| **[Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta)** | 2A | 10 | 0.5 | **50%** → **55.0%** | Nenhuma (`50 m` maior alcance padrão) | Sim | 2 feixes; `1.0 s` subida, `2.0 s` retenção de graça |
| **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** | 4B | 10 | 0.5 | 20% → **33.3%** | 2 saltos / `9 m` / fixo **50%** | Sim | `5.0×` CD; Micro-ondas oculto conta para GunCO |
| **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** | 4B | 12 | 0.5 | 20% → **31.1%** | 2 saltos / `8 m` / fixo **60%** | Sim (`1 m`) | Bateria recarregável; encadeamento multi-origem por PT |
| **[Amprex](https://wfsim.app/weapons/Amprex)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 saltos / `10 m` / 50% geo | Sim | Encadeamento multi-origem por PT |
| **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 saltos / `8 m` / 50% geo | Sim | Encadeamento multi-origem por PT; recarga `2.0 s` zera o aquecimento |
| **[Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 saltos / `6 m` / 80% geo (`50 m`) | Sim | Arch-Arma (`30 m` cadeia em Archwing); multi-origem por PT |
| **[Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)** | 3 | 8 | 0.5 | 20% → **36.7%** | Esfera `3.0 m` + perfuração infinita de corpos | **Não** | Flag separada de perfuração corporal; Firestorm funciona; Compressão 0% |
| **[Catabolista](https://wfsim.app/weapons/Catabolyst) / Coda** | 3 | 12 | 0.5 | 20% → **31.1%** | Esfera `0.7 m` + queda `9–19 m` + granada | **Não** | Raio de `0.7 m` trava profundidade de PT em `0` |
| **[Furis](https://wfsim.app/weapons/Furis) (Encarnado)** | 1 | 12 | 1.0 (barra) | **100% (Sem Aquecimento)** | Varredura larga `0.48 m` (queda `10–16 m`) | Sim | 100% dano no Tique 1; GunCO aditivo exclui Evo II |
| **[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime) (Alt)** | 1 | 12 | 1.0 | 20% → **31.1%** | `4.0 m` largura + perfuração infinita de corpos (`16 m`) | Sim (`2 m`) | Descarga do carregador; multiplicador de cabeça travado em `1×` |
| **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) (Pri/Sec)** | 4C / 2A | 12 | 0.5 | Pri 20%→31.1% / Sec **100%** | Pri: 3 × 70% bifurcações (`6 m`); Sec: 5 tentáculos | Sim (Sec `1 m`) | Secundária sem aquecimento; 5 tentáculos dividem status base |
| **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)** | 1 | 12 | **1.0** | 20% → **31.1%** | Nenhuma | Sim | `1.0` munição/tique; Sentinela mira no corpo (`0` acertos na cabeça) |

---

## 7. Mitos Comuns vs. Realidade

> [!MYTH]
> **Myth**: O Tique 1 é sempre um valor fixo de 20% (ou 15% na [Phantasma](https://wfsim.app/weapons/Phantasma)), e soltar o gatilho reseta o aquecimento instantaneamente.
> **Reality**: O relógio de aquecimento pré-avança `1 ÷ Cadência de Tiro` antes do Tique 1 resolver, então o Tique 1 escala dinamicamente com a Cadência de Tiro (o piso real da **[Phantasma](https://wfsim.app/weapons/Phantasma)** é `2%`, resultando em `15.6%` apenas a `12` de Cadência). Parar de atirar mantém 100% do aquecimento por `0.8 s` por alvo antes de decair linearmente.

> [!MYTH]
> **Myth**: Tiro Múltiplo escala armas de feixe de forma linear, igual a rifles comuns.
> **Reality**: Acertos diretos e contagem de procs escalam linearmente (`M`), mas o Tiro Múltiplo fundido também multiplica o dano base por proc por `M`, fazendo DoTs (Ígneo/Tóxico/Elétrico/Gasoso/Cortante) escalarem **quadraticamente (`M²`)**. Exceções: o feixe central da **[Phantasma](https://wfsim.app/weapons/Phantasma)**/**[Phage](https://wfsim.app/weapons/Phage)** e acertos na borda de esferas terminais não escalam.

> [!MYTH]
> **Myth**: Hunter Munitions é mais fraco em armas de feixe porque rola apenas uma vez por tique.
> **Reality**: Cada tique fundido rola 30% uma vez, mas qualquer proc Cortante herda o dano base fundido de `M×` — entregando um DPS esperado de longo prazo idêntico ao de armas padrão.

> [!MYTH]
> **Myth**: Mods de alcance do feixe ou de raio explosivo aumentam a distância de salto das cadeias.
> **Reality**: **Sinister Reach / Ruinous Extension** estendem apenas o comprimento do feixe principal (e dos tentáculos da **[Ocucor](https://wfsim.app/weapons/Ocucor)**); **Firestorm** amplia apenas esferas de dano terminais. Nenhum dos dois aumenta o alcance dos saltos da cadeia.

> [!MYTH]
> **Myth**: Penetração permite que qualquer feixe de cadeia atravesse inimigos para gerar origens extras de cadeia.
> **Reality**: Qualquer feixe com `radius > 0` trava a Penetração em `0` (incluindo **[Torid](https://wfsim.app/weapons/Torid) Encarnado**, **[Catabolista](https://wfsim.app/weapons/Catabolyst)** e **[Ignis](https://wfsim.app/weapons/Ignis)**), e a **[Boar](https://wfsim.app/weapons/Boar) Encarnado** também desabilita Penetração. Apenas feixes de cadeia com `radius == 0` (**[Amprex](https://wfsim.app/weapons/Amprex)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Larkspur](https://wfsim.app/weapons/Larkspur)**) ganham origens extras de cadeia via Penetração.

> [!MYTH]
> **Myth**: A Forma Base e a Forma Encarnada da [Torid](https://wfsim.app/weapons/Torid) usam a mesma regra de Condition Overload.
> **Reality**: Elas são exatamente opostas: a Forma Base (granada + nuvem) é **multiplicativa** e inclui o dano base plano da Evo II; a Forma Encarnada (feixe) é **aditiva** e exclui o dano base plano da Evo II.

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
| [Glaxion Vandalizada](https://wfsim.app/weapons/Glaxion_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Ignis](https://wfsim.app/weapons/Ignis) | Primary | 8 | 1 | 20% → 36.7% |
| [Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith) | Primary | 8 | 0.5 | 20% → 36.7% |
| [Panthera Prime（次要）](https://wfsim.app/weapons/Panthera_Prime) | Primary | 2 | 1 | 10% → 66.2% |
| [Panthera（次要）](https://wfsim.app/weapons/Panthera) | Primary | 2 | 1 | 10% → 66.2% |
| [Phage](https://wfsim.app/weapons/Phage) | Primary | 12 | 0.5 | 70% → 74.2% |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Primary | 12 | 0.5 | 2% → 15.6% |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Primary | 12 | 0.5 | 2% → 15.6% |
| [Quanta](https://wfsim.app/weapons/Quanta) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta) | Primary | 10 | 0.5 | 50% → 55.0% |
| [Quanta Vandalizada](https://wfsim.app/weapons/Quanta_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Rifle de Fluxo](https://wfsim.app/weapons/Flux_Rifle) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Synapse](https://wfsim.app/weapons/Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Synapse Coda](https://wfsim.app/weapons/Coda_Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Torid](https://wfsim.app/weapons/Torid) | Primary | 8 | 1 | 20% → 36.7% |
| [Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Athodai Prime（次要）](https://wfsim.app/weapons/Athodai_Prime) | Secondary | 12 | 1 | 20% → 31.1% |
| [Athodai（次要）](https://wfsim.app/weapons/Athodai) | Secondary | 12 | 1 | 20% → 31.1% |
| [Atomos](https://wfsim.app/weapons/Atomos) | Secondary | 8 | 1 | 20% → 36.7% |
| [Catabolista](https://wfsim.app/weapons/Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Catabolista Coda](https://wfsim.app/weapons/Coda_Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Cycron](https://wfsim.app/weapons/Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Embolista](https://wfsim.app/weapons/Embolist) | Secondary | 8 | 0.5 | 30% → 44.6% |
| [Furis](https://wfsim.app/weapons/Furis) | Secondary | 12 | 1 | 100% |
| [Furis-MK1](https://wfsim.app/weapons/MK1-Furis) | Secondary | 12 | 1 | 100% |
| [Gammacor](https://wfsim.app/weapons/Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Gammacor Synoid](https://wfsim.app/weapons/Synoid_Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Gaze](https://wfsim.app/weapons/gaze_secondary) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Nukor](https://wfsim.app/weapons/Nukor) | Secondary | 10 | 1 | 20% → 33.3% |
| [Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor) | Secondary | 10 | 0.5 | 20% → 33.3% |
| [Ocucor](https://wfsim.app/weapons/Ocucor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Onos](https://wfsim.app/weapons/Onos) | Secondary | 2 | 1 | 100% |
| [Spectra](https://wfsim.app/weapons/Spectra) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Spectra Vandalizada](https://wfsim.app/weapons/Spectra_Vandal) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Vermisplicer](https://wfsim.app/weapons/vermisplicer_secondary) | Secondary | 12 | 0.5 | 100% |
