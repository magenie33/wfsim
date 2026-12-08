# Status Magnético e Elétrico

:::infobox
Elementos Abordados | **Magnético** (Glacial + Elétrico) · **Elétrico** (Primário) · **Gasoso** (modelo compartilhado de piscina radial)
Relógio de Elétrico / Gasoso | Primeiro tique instantâneo em **0 s** (`t = 0..5 s`, **6 tiques**), tique fundido com **temporizadores independentes de 6 s** (sem renovação)
Magnético Pré-Quebra | **+100%** com 1 acúmulo, `+25%`/acúmulo até **+325%** (`4.25×`) em 10 acúmulos contra Escudos e Guarda Reforçada
Base da Quebra Magnética | `Q = MaxPool × 0.5% × N`, normalizado por `÷ (1 + max(W, 0) × V) × A` (**menor `W` = maior dano**)
Escala de Dano de Status | **Quadrática `S²`** no DoT Elétrico forçado da quebra Magnética (aplica no Estágio 1 e novamente no Estágio 2)
Âncora de Cabeça `L` | O acúmulo mais recente de Elétrico / Gasoso define **`L = 1 + AcertoNaCabeça%`** e o crédito de abate na cabeça para **toda a piscina**
:::

> [!TLDR] Resumo Rápido — 5 Regras que Mudam Como Você Monta Magnético e Elétrico
> * **Quebrar Escudos/Guarda Reforçada sob Magnético gera Elétrico**: Quebrar com `N` acúmulos Magnéticos dispara um pacote único de dano Elétrico de quebra *mais* força 1 proc Elétrico comum na piscina Elétrica compartilhada do alvo — usando **apenas os mods da arma que quebrou** (`+Elétrico%`, Dano de Status, Facção, Duração de Status; `+Magnético%` não faz nada).
> * **Menor bônus inato de ponto fraco `W` causa MAIS dano de quebra Magnética**: Como `W` fica no denominador (`2 ÷ (1 + W)` em humanoides), armas com `W = 0` (**todas as armas Corpo a Corpo**, **Nukor Kuva**, **Amprex**) causam **exatamente 2×** o dano de quebra Magnética de armas com `W = 1.0` (**Lanka**, **Rubico Prime**, **Nataruk**). Mods de Acerto na Cabeça nunca alteram `W`.
> * **`+Dano de Status` aplica duas vezes (`S²`) nos DoTs de quebra Magnética**: O Estágio 1 multiplica por `S`, e o proc Elétrico forçado do Estágio 2 multiplica por `S` uma segunda vez — **`+90%` de Dano de Status (`S = 1.9`) amplia os tiques do DoT de quebra em `3.61×`**.
> * **O ÚLTIMO acerto Elétrico (ou Gasoso) ancora o bônus de cabeça `L` de toda a piscina**: Sementes antigas de cabeça permanecem intactas, mas um único proc perdido no corpo derruba o segundo multiplicador de toda a piscina para `L = 1.0` e desativa o crédito de abate na cabeça — enquanto acertar um proc Elétrico na cabeça *após* uma quebra Magnética puxa a enorme semente de quebra para **`L = 1 + AcertoNaCabeça%`**.
> * **Elétrico NÃO renova duração como Ígneo**: Todos os acúmulos se fundem em um único número de tique, mas cada acúmulo expira em seu próprio temporizador de 6 s, e seu atordoamento de ~3 s no hospedeiro não pode ser renovado enquanto ativo.

## Fórmulas Principais {#key-formulas}

| Mecânica | Fórmula / Constante | Escopo e Exceções |
| --- | --- | --- |
| **Semente de Acúmulo Elétrico** | `Seed_i = 0.5 × BaseModificada × Crit × ParteAtingida_i × Facção × (1 + ModElétrico) × S` | Fixada por proc; 6 tiques ao longo de 6 s (`t = 0..5 s`, AoE de 3 m) |
| **Tique Elétrico / Gasoso** | `Tick(t) = (∑ Seed_i) × Facção × L_latest × Mitigação(t)` | `L_latest` usa a parte do corpo do acúmulo **mais recente** (`1 + AcertoNaCabeça%` vs `1.0`) |
| **Magnético Pré-Quebra** | `+100%` (1 acúmulo) + `25%`/acúmulo extra → **`+325%` em 10 acúmulos** | Multiplicativo apenas contra Escudos e Guarda Reforçada (nunca Vida); bloqueia regeneração |
| **Quebra Magnética Estágio 1** | `Q = MaxPool × 0.5% × N` · `Packet1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`; humanoides `(V=1, A=2)` → líquido **`2 ÷ (1 + W)`** |
| **Quebra Magnética Estágio 2** | 1 acúmulo Elétrico forçado (acerto no corpo, define `L_latest = 1.0`): `Tick = 0.5 × Packet1 × S × (1 + ModElétrico) × F` | **Dupla aplicação `S²`** em `+Dano de Status`; ignora `+Magnético%` |

---

## 1. Por Que Magnético e Elétrico Compartilham o Mesmo Fluxo {#overview}

**Elétrico** é um elemento primário e **Magnético** (Glacial + Elétrico) é um elemento combinado, mas no nível do motor do jogo ambos estão fortemente acoplados:

1. **Quebrar Escudos ou Guarda Reforçada sob Magnético gera Elétrico diretamente**: um pacote imediato de quebra em dano Elétrico puro **mais** um acúmulo forçado de status Elétrico comum.
2. **Ambos entram exatamente na mesma piscina Elétrica consolidada**: o proc forçado de quebra compartilha o relógio e o acumulador da piscina — e redefine temporariamente a âncora de parte do corpo `L` de toda a piscina para corpo (`1.0`).
3. **Elétrico e Gasoso compartilham a "segunda camada de impacto na cabeça"**: são os únicos dois status de DoT cujos tiques atingem fisicamente uma parte do corpo, portanto dominar as regras de âncora do último acúmulo de Elétrico explica Gasoso ao mesmo tempo.

:::diagram mag-elec-pool

---

## 2. Status Elétrico (Cadeia de Tesla) {#electricity}

### Propriedades Base e o Terceiro Modelo de DoT {#electricity-base}

Os status de DoT do Warframe usam **três** modelos distintos no motor — Elétrico (e Gasoso) usam o Modelo 3:

| Modelo do Motor | Status | Exibição de Tique | Temporizadores de Duração |
| --- | --- | --- | --- |
| **1 · Independente** | Cortante, Tóxico | Número separado por acúmulo | Temporizador independente de 6 s por acúmulo |
| **2 · Fundido + Renovação** | Ígneo | 1 tique fundido/s | Todo novo acúmulo **renova todos os acúmulos antigos** |
| **3 · Fundido, Sem Renovação** | **Elétrico, Gasoso** | 1 tique fundido/s | **Temporizadores independentes de 6 s — acúmulos antigos nunca renovam** |

Cinco parâmetros fixos do Elétrico:
* **Atraso de 0 segundo (Tique 1 instantâneo)**: Bate em `t = 0, 1, 2, 3, 4, 5 s` (**6 tiques** nos 6 s base; mesmo com Duração de Status fortemente negativa o tique em `t = 0` ainda dispara).
* **Acúmulos ilimitados** com raio fixo de arco de **3 m** ao redor do hospedeiro.
* **Atordoamento não renovável de ~3 s**: Apenas o hospedeiro afetado é atordoado (vizinhos em 3 m sofrem apenas dano). A duração do atordoamento ignora Duração de Status e **não pode ser renovada enquanto ativa**.

### Fórmula Exata do Dano Elétrico {#electricity-formula}

```text
Semente do Acúmulo S(i) = Base Modificada × Crit × Parte Atingida × Facção × Dano de Status S
Dano Base do Tique      = 0.5 × (Σ S(i)) × (1 + Mod Elétrico%) × Facção
Dano Final do Tique     = Dano Base do Tique × Multiplicador de Pouso L × Armadura / Resistências / Viral Atuais
```

| Termo | Significado |
| --- | --- |
| `Base Modificada` | Dano base × apenas mods de dano base (sem mods elementais; armas de feixe também multiplicam pelo Tiro Múltiplo fundido `M` e pelo aquecimento atual) |
| `Parte Atingida` | `1.0` corpo · `3 × (1 + AcertoNaCabeça%)` em cabeças padrão (críticos na cabeça dobram o dano crítico: `1 + k × (2×CD - 1)`) |
| `Facção` | Entra **duas vezes (`F²`)** — uma vez em `S(i)` e novamente no tique consolidado |
| `L` | `1 + AcertoNaCabeça%` quando a piscina está ancorada na cabeça · `1.0` quando ancorada no corpo |

### Segunda Camada de Pouso na Cabeça `L` e Âncora do Último Acúmulo {#headshot-anchor}

Tiques de Tóxico, Ígneo, Cortante e Explosivo não atingem uma parte do corpo — bônus de Acerto na Cabeça aplicam-se apenas uma vez dentro da semente inicial. **Apenas tiques de Elétrico e Gasoso atingem uma parte do corpo**, multiplicando *toda a piscina consolidada* uma segunda vez por **`L = 1 + AcertoNaCabeça%`** quando ancorada na cabeça (Arcanos **Precisão Letal**, evoluções Encarnadas de Acerto na Cabeça; exclui mods de acuidade em ponto fraco).

* **Exemplo (`+80%` de dano de Acerto na Cabeça)**: acerto padrão na cabeça = `3 × 1.8 = 5.4×`. Acertos na cabeça de Tóxico/Ígneo ficam em **`5.4×`**, enquanto Elétrico e Gasoso chegam a `5.4 × 1.8 =` **`9.72×`**.
* **Regra da âncora do último acúmulo**:
  1. **Sementes antigas nunca encolhem**: sementes anteriores de cabeça ou crítico na cabeça mantêm integralmente seu valor fixado.
  2. **O acúmulo aplicado mais recentemente define `L` e o crédito de abate na cabeça para toda a piscina**: 10 procs na cabeça seguidos por 1 proc no corpo derrubam instantaneamente toda a piscina para `L = 1.0` (sem crédito de abate na cabeça); 10 procs no corpo seguidos por 1 proc na cabeça elevam todos os 11 acúmulos para `L = 1 + AcertoNaCabeça%` (e contam tiques letais como abates na cabeça).
* **Arcos nos vizinhos em 3 m**: Vizinhos recebem a semente consolidada completa do hospedeiro (incluindo dano semeado na cabeça) sem ganhar um ícone de status. Se um vizinho também recebe `L` depende da geometria 3D entre a parte do último proc do hospedeiro e a parte atingível mais próxima do vizinho (~**5%** em poses de multidão ancoradas na cabeça; **0%** / `L = 1.0` em arcos ancorados no corpo ou de quebra Magnética em terreno plano). Arcos Elétricos param imediatamente quando o hospedeiro morre.

> [!BUILD]
> Em armas Elétricas ou Gasosas focadas em Acerto na Cabeça (como a **Laetum** com **Precisão Letal (Armas Secundárias)**), mantenha seu último proc na cabeça: contagens idênticas de acertos (`2` cabeça + `1` corpo) diferem em **`1.8×`** inteiros dependendo apenas de o último proc ter acertado a cabeça ou o corpo.

:::example Exemplo Resolvido: Ordem Mista Cabeça/Corpo Altera Tiques Elétricos em 1.8×
**Configuração**: **Laetum** forma base (`160` base modificada, `2.2×` CD base), `+80%` Acerto na Cabeça (`P = 5.4`, `L = 1.8`), `+200%` Elétrico (`×3`), alvo sem armadura.
Semente por acúmulo (`× 0.5`): corpo sem crítico **`80`** · cabeça sem crítico **`432`** · crítico amarelo na cabeça **`1,900.8`**.

| Sequência de Procs | Fórmula Consolidada | Tique Exibido | Abate na Cabeça? |
| --- | --- | :---: | :---: |
| **Cabeça → Cabeça → Corpo** (sem crítico) | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **Não** (último = corpo) |
| **Corpo → Cabeça → Cabeça** (sem crítico) | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **Sim** (último = cabeça) |
| **Cabeça (crítico) → Cabeça → Corpo** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **Não** (mantém semente crítica, perde `1.8×`) |
| **Corpo → Corpo → Cabeça (crítico)** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **Sim** (toda a piscina recebe `1.8×`) |

Gasoso segue exatamente a mesma matemática.
:::

---

## 3. Gasoso vs. Elétrico {#gas-vs-electricity}

Gasoso (Ígneo + Tóxico) compartilha com Elétrico o **primeiro tique instantâneo em 0 s**, o **tique fundido com temporizadores independentes de 6 s**, a **âncora `L` do último acúmulo** e o **crédito de abate da arma**, com 4 diferenças principais:

| Dimensão | Elétrico | Gasoso |
| --- | --- | --- |
| **Escala com Mods Elementais** | **Sim** — `(1 + Elétrico%)` | **Não** — ignora mods Ígneos e Tóxicos |
| **Limite de Acúmulos e Raio** | **Ilimitado** · fixo em **3 m** | **10 acúmulos** · **3 m** + `0.3 m`/acúmulo (máx. **6 m**) |
| **Após a Morte do Hospedeiro** | Arcos somem imediatamente | **Nuvem permanece ancorada e termina os tiques** |
| **Controle de Grupo** | Atordoamento de ~3 s no hospedeiro (não renovável) | Nenhum |

---

## 4. Status Magnético e Procs de Quebra em Dois Estágios {#magnetic}

Magnético se resolve em duas fases distintas: **amplificação pré-quebra** e a **explosão de quebra em dois estágios**.

:::widget magnetic-break

### Fase 1: Pré-Quebra (Acúmulos de Perturbação Magnética) {#magnetic-disrupt}
* **Duração e Limite**: **6 s** por acúmulo, limitado a **10 acúmulos** (substituição FIFO entre todas as fontes).
* **Multiplicador em Escudo e Guarda Reforçada**: **+100%** (`2.00×`) em 1 acúmulo, **+25%** por acúmulo adicional, até **+325% (`4.25×`) em 10 acúmulos**; também interrompe a regeneração natural de escudos. Aplica-se estritamente a Escudos e Guarda Reforçada — nunca à Vida.

### Fase 2: O Momento da Quebra (Fórmula de 4 Passos) {#magnetic-break}

No instante em que Escudos ou Guarda Reforçada se rompem carregando `N` acúmulos Magnéticos (`1 ≤ N ≤ 10`), o motor **fixa `N`** e atribui **todos os modificadores (`W`, `+Elétrico%`, Dano de Status, Duração de Status, Facção) à arma que realizou a quebra** — mesmo que outra arma preparadora tenha aplicado todos os 10 acúmulos Magnéticos:

```text
Passo 1 · Fonte Bruta:         Q = Escudo ou Guarda Reforçada Máxima × 0.5% × N
Passo 2 · Norm. de Fraqueza:   Norm = Q ÷ (1 + max(W, 0) × V)
                               Semente Base de Quebra = Norm × S (1ª) × Fator do Alvo A × Buff Final
Passo 3 · Pacote Estágio 1:    Packet1 = Semente Base de Quebra × Facção × Armadura / Resistências
Passo 4 · Proc Elét. Estágio 2: Semente Forçada = Semente Base de Quebra × S (2ª → S²) × Facção
```

* **Estágio 1 (Pacote Único de Quebra)**: Acerto fixo no corpo, não pode dar crítico, ignora bônus de Acerto na Cabeça e `+Magnético%`, ainda causa dano mesmo se o alvo for imune a *procs* Elétricos, e **encadeia em cascata** para uma segunda quebra Magnética se o pacote de quebra da Guarda Reforçada estilhaçar os Escudos logo abaixo.
* **Estágio 2 (Proc Elétrico Forçado — Dupla Aplicação `S²`)**: Empurra 1 acúmulo Elétrico comum na piscina compartilhada (primeiro tique em `0 s`, `6 s`, arco de `3 m`). Como `S` se aplica no Passo 2 e novamente no Passo 4, **Dano de Status escala o DoT quadraticamente (`S²`)** — `+90%` de Dano de Status (`S = 1.9`) multiplica os tiques do DoT de quebra por **`3.61×`**. Usa **`+Elétrico%`**, Duração de Status e Facção (`F²`) da arma que quebrou, ignorando `+Magnético%`.

### Todas as 5 Faixas de Ponto Fraco Inato (`W`) das Armas {#weakpoint-tiers}

**`W`** é uma propriedade inata oculta gravada no perfil base de cada arma (herdada por formas Encarnadas e disparos alternativos; **completamente inalterada por mods de Acerto na Cabeça, Precisão Letal ou evoluções**). Como `W` fica no denominador `1 + max(W, 0) × V`, **menor `W` gera maior dano de quebra Magnética**:

:::diagram mag-w-tiers

| `W` Nativo | Mult. Humanoide `2÷(1+W)` | % da Piscina (10 Acúm.) | Padrão de Classe e Armas Representativas |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **Todas as Armas Corpo a Corpo** (**Glaive Prime**, **Xoris**, **Harmonia**, **Ódio**, **Okina Prime**), maioria das Arch-Armas (**Grattler**, **Imperator Vandalizada**, **Ayanga Kuva**, **Corvas Prime**), feixes/lançadores sem bônus de ponto fraco (**Amprex**, **Ignis Quimérica**, **Arca Plasmor Tenet**, **Ogris Kuva**, **Tonkor Kuva**, **Envoy Tenet**, **Stahlta**, **Scourge Prime**, **Nukor Kuva**, **Atomos**, **Gammacor**, **Kompressa Prime**, **Spectra Vandalizada**, **Pox Coda**, **Angstrum Prisma**) |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | Rifles automáticos, escopetas, pistolas automáticas, armas de Sentinela (**Torid**, **Glaxion Tenet**, **Phantasma Prime**, **Boar Prime**, **Strun Prime**, **Felarx**, **Cedo Prime**, **Sobek Kuva**, **Bramma Kuva**, **Zarr Kuva**, **Chakkhurr Kuva**, **Braton Prime**, **Boltor Prime**, **Soma Prime**, **Cycron Tenet**, **Ocucor**, **Furis**, **Toxocistas Duplas**, **Epitaph Prime**, **Verglas Prime**, **Helstrum**) |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **Exatamente 6 rifles de precisão clássicos**: **Vectis / Vectis Prime**, **Vulkar / Vulkar Quimérica**, **Snipetron / Snipetron Vandalizada** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | Rifles semi/rajada, pistolas de precisão, facas de arremesso (**Phenmor**, **Burston Prime**, **Latron Prime**, **Sybaris Prime**, **Tiberon Prime**, **Lenz**, **Ferrox**, **Laetum**, **Lex Prime**, **Sicarus Prime**, **Knell Prime**, **Plinx Tenet**, **Catabolista Coda**, **Athodai Prime**, **Grimório**, **Marelok**, **Mausolon**, **Cyngas**) |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | Arcos, rifles de precisão/canhões elétricos de topo e exceções explosivas selecionadas (**Lanka**, **Rubico / Rubico Prime**, **Perigale Prime**, **Opticor Vandalizada**, **Nataruk**, **Pavor**, **Paris Prime**, **Cernos Prime**, **Daikyu Prime**, **Cinta**, **Miter**, **Acceltra Prime**, **Akarius Prime**) |

**Fatores de Ponto Fraco do Alvo `(V, A)`**:
* **Humanoides Padrão** (Artilheira Pesada, Tripulante, Thrax, Legacyte): `V = 1.0, A = 2.0` → diferença completa de `2×` entre `W = 0.0` e `W = 1.0`.
* **Demolidor Devorador**: `V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)` (todas as 5 faixas ficam dentro de 5% de `2.00 × Q`).
* **Babau Techrot e Acólitos**: Pulam a normalização → valor plano de **`1.00 × Q`** independentemente de `W`.

### Interação com Piscinas Elétricas de Acerto na Cabeça {#headshot-pool-interaction}

Como o proc Elétrico forçado do Estágio 2 entra na piscina compartilhada como **acerto no corpo**:
1. Quebrar puxa temporariamente uma piscina Elétrica já ancorada na cabeça para `L = 1.0` (sementes anteriores na cabeça permanecem intactas).
2. Acertar **1 proc Elétrico comum na cabeça após a quebra** vira toda a piscina de volta para `L = 1 + AcertoNaCabeça%` — **amplificando até mesmo a enorme semente de quebra Magnética derivada de Escudo/Guarda Reforçada pelo seu bônus de Acerto na Cabeça**.

> [!BUILD]
> Para maximizar o dano de quebra Magnética contra Guarda Reforçada de Eximus no Percurso de Aço: quebre com uma arma de **`W = 0.0` ou `W = 0.2`** equipada com **`+Dano de Status` (`S²`)** e **`+Elétrico%`** (nunca empilhe `+Magnético%` esperando quebras maiores), e então acerte um proc Elétrico na cabeça se estiver usando **Precisão Letal**.

---

## 5. Exemplos de Cálculo Resolvidos {#worked-examples}

:::example Quebra de Guarda Reforçada Passo a Passo: Laetum (W=0.5) do Básico até S² + Facção + Puxada na Cabeça Pós-Quebra
**Alvo**: Artilheira Pesada Corrompida Eximus Nv.50 do Percurso de Aço (sem armadura, Guarda Reforçada máxima **`103,623`**, `V=1, A=2`) com **10 acúmulos Magnéticos**.
**Arma Quebradora**: **Laetum** (`W = 0.5`, `+80%` Acerto na Cabeça, `+200%` Magnético).

1. **Fonte bruta**: `Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **Normalização de fraqueza**: `5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **Progressão camada por camada**:
   * **Sem mods** (sem Elétrico, sem S, sem Facção): Estágio 1 **`6,908`** · Tique Estágio 2 **`3,454`** (6 tiques = `20,724`; `+200%` Magnético e `+80%` cabeça têm efeito 0 aqui).
   * **`+165%` Elétrico**: Estágio 1 continua **`6,908`** · Tique Estágio 2 `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**.
   * **Adicionar `+90%` Dano de Status (`S = 1.9`)**: Estágio 1 **`13,126`** (`1× S`) · Tique Estágio 2 **`33,044`** (`1.9² = 3.61×` sobre `9,153`).
   * **Adicionar `+55%` Facção (`F = 1.55`)**: Estágio 1 **`20,345`** · Tique Estágio 2 **`79,387`** (`F²`).
   * **Com `900` de Armadura** (`51.96%` RD, `× 0.4804`): Estágio 1 **`9,774`** · Tique Estágio 2 **`38,138`**.
   * **Sem armadura + 1 proc Elétrico na cabeça pós-quebra (`L = 1.8`)**: A semente de quebra sozinha salta para **`142,897`/tique**.
:::

:::example Todas as 5 Faixas W Quebrando o Mesmo Escudo de Tripulante Nv.100 PA (Escudo Máx. 19,157 · 10 Acúm. · Q = 957.85)
| Faixa da Arma Quebradora | Norm `Q÷(1+W)` | Estágio 1 Limpo | Tique Elét. Limpo | `+165% Elét +90% S`: Estágio 1 | `+165% Elét +90% S`: Tique (`S²`) | Razão vs. `W=1.0` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**: **Nukor Kuva** / **Glaive Prime** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**: **Torid** / **Cycron Tenet** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**: **Vectis Prime** / **Vulkar Quimérica** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**: **Laetum** / **Burston Prime** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**: **Lanka** / **Rubico Prime** / **Nataruk** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

Verificações pontuais por nível e 1 acúmulo: **Nukor Kuva** (`W = 0`, 10 acúmulos) bate `806` no Nv.80 (`16,128` escudo), `661` com `-18%` de **Shield Disruption** (`13,225`), `958` no Nv.100 (`19,157`) e `1,097` no Nv.120 (`21,948`). Com 1 acúmulo em um Tripulante de `14,789` de escudo (`Q = 73.95`), **Gammacor** (`W = 0`) bate **`74`** vs **Lanka** (`W = 1.0`) **`37`** (e `92` vs `46` em um Tripulante de Elite de `18,486` de escudo).
:::

:::example Comparando Classes de Alvos (Humanoide vs. Demolidor Devorador vs. Babau/Acólito · Piscina 100k · 900 Armadura)
**Configuração**: `100,000` Escudo/Guarda Reforçada, 10 acúmulos Magnéticos (`Q = 5,000`), `+165%` Elétrico, `+90%` Dano de Status (`S = 1.9`), `+55%` Facção (`1.55`), `+80%` Cabeça (`L = 1.8`), `900` Armadura (`× 0.4804`).

| Classe do Alvo `(V, A)` | Arma `W` | Norm | Estágio 1 (Pós-Armadura) | Tique Estágio 2 (Corpo) | Puxada na Cabeça Pós-Quebra (`L=1.8`) |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Humanoide Padrão** (`V=1.0, A=2.0`) | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| Mesmo | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| Mesmo | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **Demolidor Devorador** (`V=0.05, A=2.0`) | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **Babau Techrot / Acólitos** (`1.0 × Q`) | Qualquer `W` | 5,000 *(×1)* | **7,074** | **27,603** | **49,686** |
:::

---

## 6. Comparação de Referência Rápida {#quick-reference}

| Dimensão | Magnético (Perturbação + Quebra) | Elétrico (Cadeia de Tesla) | Gasoso (Nuvem de Gás) |
| --- | --- | --- | --- |
| **Elementos** | Glacial + Elétrico | Primário (Elétrico) | Ígneo + Tóxico |
| **Primeiro Tique e Duração** | Pacote instantâneo + Elétrico forçado `0 s` (`6 s`) | **`0 s`** (`0..5 s`, 6 tiques) | **`0 s`** (`0..5 s`, 6 tiques) |
| **Limite de Acúmulos** | `10` acúmulos (FIFO) | **Ilimitado** | **`10` acúmulos** |
| **Modelo de Temporizador** | Fixa `N` na quebra; entra na piscina Elétrica | Tique fundido, temporizadores independentes (sem renovação) | Tique fundido, temporizadores independentes (sem renovação) |
| **Escala com Mods Elementais** | Ignora Magnético%; **usa Elétrico% da quebradora** | **Sim** `(1 + Elétrico%)` | **Não** (ignora Ígneo e Tóxico) |
| **Dano de Status** | Pacote `1×`, Elétrico forçado **`S²` dupla aplicação** | `1×` (`S`) | `1×` (`S`) |
| **Ponto Fraco Inato `W`** | **Inverso**: `2÷(1+W)` em humanoides | Nenhum | Nenhum |
| **2ª Camada de Pouso `L`** | Entra como corpo; ancorado pelo último acúmulo Elétrico | **Sim** (último acúmulo define toda a piscina) | **Sim** (último acúmulo define toda a piscina) |
| **Área e Morte** | Herda arco de 3 m; some ao morrer | Fixo em **3 m**; some quando o hospedeiro morre | **3 m → 6 m**; **persiste após a morte do hospedeiro** |
| **CC / Utilidade** | `+100%–+325%` vs. Escudo/GR, para regeneração | Atordoamento de ~3 s no hospedeiro (**não renovável**) | Nenhum |

---

## 7. Mitos Comuns vs. Realidade {#misconceptions}

> [!MYTH]
> **Myth**: A quebra Magnética sempre causa 3%/acúmulo do Escudo/Guarda Reforçada máximos, de forma idêntica em todas as armas.
> **Reality**: O coeficiente base é **0.5%/acúmulo**, dividido por `1 + max(W, 0) × V` e multiplicado pelo fator do alvo `A`. Em humanoides (`2 ÷ (1 + W)`), **armas com `W = 0` (todas as Corpo a Corpo, Nukor Kuva) causam 2×** o dano de quebra de **armas com `W = 1.0` (Lanka, Rubico Prime)**.

> [!MYTH]
> **Myth**: Equipar Precisão Letal ou mods de Acerto na Cabeça aumenta `W` e prejudica o dano da quebra Magnética.
> **Reality**: `W` é um atributo inato fixo da arma, inalterado por qualquer mod, arcano ou evolução. Dano de Acerto na Cabeça nunca reduz quebras Magnéticas — e até as amplifica assim que um proc Elétrico na cabeça pós-quebra ancora a piscina em `L`.

> [!MYTH]
> **Myth**: A quebra Magnética usa os mods da arma que aplicou Magnético e escala com `+Magnético%`.
> **Reality**: Todos os atributos vêm da **arma que quebra o Escudo ou a Guarda Reforçada**. O Estágio 2 ignora `+Magnético%` e escala com **`+Elétrico%`**, Duração de Status, Facção e Dano de Status da arma quebradora.

> [!MYTH]
> **Myth**: Dano de Status se aplica apenas uma vez aos procs Elétricos da quebra Magnética.
> **Reality**: O Estágio 1 multiplica por `S`, e o proc Elétrico forçado do Estágio 2 multiplica por `S` uma segunda vez — produzindo **escala quadrática `S²`** (`+90%` Dano de Status = `3.61×` dano por tique).

> [!MYTH]
> **Myth**: Elétrico renova a duração e o atordoamento indefinidamente como Ígneo.
> **Reality**: Elétrico se funde em um único número exibido, mas **cada acúmulo expira em seu próprio temporizador de 6 s**, e seu atordoamento de ~3 s **não pode ser renovado enquanto ativo**.

> [!MYTH]
> **Myth**: Acertar o corpo depois de acertos na cabeça não afeta os acúmulos anteriores de Elétrico ou Gasoso na cabeça.
> **Reality**: Sementes anteriores de cabeça permanecem intactas, mas **a parte do corpo do proc mais recente define imediatamente o multiplicador de pouso `L` e o crédito de abate na cabeça de toda a piscina** (`Cabeça → Cabeça → Corpo` vs `Corpo → Cabeça → Cabeça` difere em `1 + AcertoNaCabeça%`).
