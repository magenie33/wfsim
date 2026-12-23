> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/pt/mechanics/magnetic-electricity | Simulator: https://wfsim.app/pt/mechanics/magnetic-electricity#magnetic-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/magnetic-electricity | Reuse: https://wfsim.app/pt/reuse

# Status Magnético e Elétrico

- **Elementos Abordados**: **Magnético** (Glacial + Elétrico) · **Elétrico** (Primário) · **Gasoso** (modelo compartilhado de piscina radial)
- **Relógio de Elétrico / Gasoso**: Primeiro tique instantâneo em **0 s** (`t = 0..5 s`, **6 tiques**), tique fundido com **temporizadores independentes de 6 s** (sem renovação)
- **Magnético Pré-Quebra**: **+100%** com 1 acúmulo, `+25%`/acúmulo até **+325%** (`4.25×`) em 10 acúmulos contra Escudos e Guarda Reforçada
- **Base da Quebra Magnética**: `Q = MaxPool × 0.5% × N`, normalizado por `÷ (1 + max(W, 0) × V) × A` (**menor `W` = maior dano**)
- **Escala de Dano de Status**: **Quadrática `S²`** no DoT Elétrico forçado da quebra Magnética (aplica no Estágio 1 e novamente no Estágio 2)
- **Âncora de Cabeça `L`**: O acúmulo mais recente de Elétrico / Gasoso define **`L = 1 + AcertoNaCabeça%`** e o crédito de abate na cabeça para **toda a piscina**


> [!TLDR] Resumo Rápido — 5 Regras que Mudam Como Você Monta Magnético e Elétrico
> * **Quebrar Escudos/Guarda Reforçada sob Magnético gera Elétrico**: Quebrar com `N` acúmulos Magnéticos dispara um pacote único de dano Elétrico de quebra *mais* força 1 proc Elétrico comum na piscina Elétrica compartilhada do alvo — usando **apenas os mods da arma que quebrou** (`+Elétrico%`, Dano de Status, Facção, Duração de Status; `+Magnético%` não faz nada).
> * **Menor bônus inato de ponto fraco `W` causa MAIS dano de quebra Magnética**: Como `W` fica no denominador (`2 ÷ (1 + W)` em humanoides), armas com `W = 0` (**todas as armas Corpo a Corpo**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Amprex](https://wfsim.app/weapons/Amprex)**) causam **exatamente 2×** o dano de quebra Magnética de armas com `W = 1.0` (**[Lanka](https://wfsim.app/weapons/Lanka)**, **[Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)**). Mods de Acerto na Cabeça nunca alteram `W`.
> * **`+Dano de Status` aplica duas vezes (`S²`) nos DoTs de quebra Magnética**: O Estágio 1 multiplica por `S`, e o proc Elétrico forçado do Estágio 2 multiplica por `S` uma segunda vez — **`+90%` de Dano de Status (`S = 1.9`) amplia os tiques do DoT de quebra em `3.61×`**.
> * **O ÚLTIMO acerto Elétrico (ou Gasoso) ancora o bônus de cabeça `L` de toda a piscina**: Sementes antigas de cabeça permanecem intactas, mas um único proc perdido no corpo derruba o segundo multiplicador de toda a piscina para `L = 1.0` e desativa o crédito de abate na cabeça — enquanto acertar um proc Elétrico na cabeça *após* uma quebra Magnética puxa a enorme semente de quebra para **`L = 1 + AcertoNaCabeça%`**.
> * **Elétrico NÃO renova duração como Ígneo**: Todos os acúmulos se fundem em um único número de tique, mas cada acúmulo expira em seu próprio temporizador de 6 s, e seu atordoamento de ~3 s no hospedeiro não pode ser renovado enquanto ativo.

## Fórmulas Principais

| Mecânica | Fórmula / Constante | Escopo e Exceções |
| --- | --- | --- |
| **Semente de Acúmulo Elétrico** | `Seed_i = 0.5 × BaseModificada × Crit × ParteAtingida_i × Facção × (1 + ModElétrico) × S` | Fixada por proc; 6 tiques ao longo de 6 s (`t = 0..5 s`, AoE de 3 m) |
| **Tique Elétrico / Gasoso** | `Tick(t) = (∑ Seed_i) × Facção × L_latest × Mitigação(t)` | `L_latest` usa a parte do corpo do acúmulo **mais recente** (`1 + AcertoNaCabeça%` vs `1.0`) |
| **Magnético Pré-Quebra** | `+100%` (1 acúmulo) + `25%`/acúmulo extra → **`+325%` em 10 acúmulos** | Multiplicativo apenas contra Escudos e Guarda Reforçada (nunca Vida); bloqueia regeneração |
| **Quebra Magnética Estágio 1** | `Q = MaxPool × 0.5% × N` · `Packet1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`; humanoides `(V=1, A=2)` → líquido **`2 ÷ (1 + W)`** |
| **Quebra Magnética Estágio 2** | 1 acúmulo Elétrico forçado (acerto no corpo, define `L_latest = 1.0`): `Tick = 0.5 × Packet1 × S × (1 + ModElétrico) × F` | **Dupla aplicação `S²`** em `+Dano de Status`; ignora `+Magnético%` |

---

## 1. Por Que Magnético e Elétrico Compartilham o Mesmo Fluxo

**Elétrico** é um elemento primário e **Magnético** (Glacial + Elétrico) é um elemento combinado, mas no nível do motor do jogo ambos estão fortemente acoplados:

1. **Quebrar Escudos ou Guarda Reforçada sob Magnético gera Elétrico diretamente**: um pacote imediato de quebra em dano Elétrico puro **mais** um acúmulo forçado de status Elétrico comum.
2. **Ambos entram exatamente na mesma piscina Elétrica consolidada**: o proc forçado de quebra compartilha o relógio e o acumulador da piscina — e redefine temporariamente a âncora de parte do corpo `L` de toda a piscina para corpo (`1.0`).
3. **Elétrico e Gasoso compartilham a "segunda camada de impacto na cabeça"**: são os únicos dois status de DoT cujos tiques atingem fisicamente uma parte do corpo, portanto dominar as regras de âncora do último acúmulo de Elétrico explica Gasoso ao mesmo tempo.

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

## 2. Status Elétrico (Cadeia de Tesla)

### Propriedades Base e o Terceiro Modelo de DoT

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

### Fórmula Exata do Dano Elétrico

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

### Segunda Camada de Pouso na Cabeça `L` e Âncora do Último Acúmulo

Tiques de Tóxico, Ígneo, Cortante e Explosivo não atingem uma parte do corpo — bônus de Acerto na Cabeça aplicam-se apenas uma vez dentro da semente inicial. **Apenas tiques de Elétrico e Gasoso atingem uma parte do corpo**, multiplicando *toda a piscina consolidada* uma segunda vez por **`L = 1 + AcertoNaCabeça%`** quando ancorada na cabeça (Arcanos **Precisão Letal**, evoluções Encarnadas de Acerto na Cabeça; exclui mods de acuidade em ponto fraco).

* **Exemplo (`+80%` de dano de Acerto na Cabeça)**: acerto padrão na cabeça = `3 × 1.8 = 5.4×`. Acertos na cabeça de Tóxico/Ígneo ficam em **`5.4×`**, enquanto Elétrico e Gasoso chegam a `5.4 × 1.8 =` **`9.72×`**.
* **Regra da âncora do último acúmulo**:
  1. **Sementes antigas nunca encolhem**: sementes anteriores de cabeça ou crítico na cabeça mantêm integralmente seu valor fixado.
  2. **O acúmulo aplicado mais recentemente define `L` e o crédito de abate na cabeça para toda a piscina**: 10 procs na cabeça seguidos por 1 proc no corpo derrubam instantaneamente toda a piscina para `L = 1.0` (sem crédito de abate na cabeça); 10 procs no corpo seguidos por 1 proc na cabeça elevam todos os 11 acúmulos para `L = 1 + AcertoNaCabeça%` (e contam tiques letais como abates na cabeça).
* **Arcos nos vizinhos em 3 m**: Vizinhos recebem a semente consolidada completa do hospedeiro (incluindo dano semeado na cabeça) sem ganhar um ícone de status. Se um vizinho também recebe `L` depende da geometria 3D entre a parte do último proc do hospedeiro e a parte atingível mais próxima do vizinho (~**5%** em poses de multidão ancoradas na cabeça; **0%** / `L = 1.0` em arcos ancorados no corpo ou de quebra Magnética em terreno plano). Arcos Elétricos param imediatamente quando o hospedeiro morre.

> [!BUILD]
> Em armas Elétricas ou Gasosas focadas em Acerto na Cabeça (como a **[Laetum](https://wfsim.app/weapons/Laetum)** com **Precisão Letal (Armas Secundárias)**), mantenha seu último proc na cabeça: contagens idênticas de acertos (`2` cabeça + `1` corpo) diferem em **`1.8×`** inteiros dependendo apenas de o último proc ter acertado a cabeça ou o corpo.

#### Exemplo Resolvido: Ordem Mista Cabeça/Corpo Altera Tiques Elétricos em 1.8×

**Configuração**: **[Laetum](https://wfsim.app/weapons/Laetum)** forma base (`160` base modificada, `2.2×` CD base), `+80%` Acerto na Cabeça (`P = 5.4`, `L = 1.8`), `+200%` Elétrico (`×3`), alvo sem armadura.
Semente por acúmulo (`× 0.5`): corpo sem crítico **`80`** · cabeça sem crítico **`432`** · crítico amarelo na cabeça **`1,900.8`**.

| Sequência de Procs | Fórmula Consolidada | Tique Exibido | Abate na Cabeça? |
| --- | --- | :---: | :---: |
| **Cabeça → Cabeça → Corpo** (sem crítico) | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **Não** (último = corpo) |
| **Corpo → Cabeça → Cabeça** (sem crítico) | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **Sim** (último = cabeça) |
| **Cabeça (crítico) → Cabeça → Corpo** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **Não** (mantém semente crítica, perde `1.8×`) |
| **Corpo → Corpo → Cabeça (crítico)** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **Sim** (toda a piscina recebe `1.8×`) |

Gasoso segue exatamente a mesma matemática.


---

## 3. Gasoso vs. Elétrico

Gasoso (Ígneo + Tóxico) compartilha com Elétrico o **primeiro tique instantâneo em 0 s**, o **tique fundido com temporizadores independentes de 6 s**, a **âncora `L` do último acúmulo** e o **crédito de abate da arma**, com 4 diferenças principais:

| Dimensão | Elétrico | Gasoso |
| --- | --- | --- |
| **Escala com Mods Elementais** | **Sim** — `(1 + Elétrico%)` | **Não** — ignora mods Ígneos e Tóxicos |
| **Limite de Acúmulos e Raio** | **Ilimitado** · fixo em **3 m** | **10 acúmulos** · **3 m** + `0.3 m`/acúmulo (máx. **6 m**) |
| **Após a Morte do Hospedeiro** | Arcos somem imediatamente | **Nuvem permanece ancorada e termina os tiques** |
| **Controle de Grupo** | Atordoamento de ~3 s no hospedeiro (não renovável) | Nenhum |

---

## 4. Status Magnético e Procs de Quebra em Dois Estágios

Magnético se resolve em duas fases distintas: **amplificação pré-quebra** e a **explosão de quebra em dois estágios**.


### Fase 1: Pré-Quebra (Acúmulos de Perturbação Magnética)
* **Duração e Limite**: **6 s** por acúmulo, limitado a **10 acúmulos** (substituição FIFO entre todas as fontes).
* **Multiplicador em Escudo e Guarda Reforçada**: **+100%** (`2.00×`) em 1 acúmulo, **+25%** por acúmulo adicional, até **+325% (`4.25×`) em 10 acúmulos**; também interrompe a regeneração natural de escudos. Aplica-se estritamente a Escudos e Guarda Reforçada — nunca à Vida.

### Fase 2: O Momento da Quebra (Fórmula de 4 Passos)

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

### Todas as 5 Faixas de Ponto Fraco Inato (`W`) das Armas

**`W`** é uma propriedade inata oculta gravada no perfil base de cada arma (herdada por formas Encarnadas e disparos alternativos; **completamente inalterada por mods de Acerto na Cabeça, Precisão Letal ou evoluções**). Como `W` fica no denominador `1 + max(W, 0) × V`, **menor `W` gera maior dano de quebra Magnética**:

```text
Magnetic Break Humanoid Multiplier  2 / (1 + W)   (lower W = higher break damage)
  W = 0.0  [####################]  2.00x Q  (10.0% pool @ 10 stacks) — All Melee, Kuva Nukor, Amprex
  W = 0.2  [################    ]  1.67x Q  ( 8.3% pool @ 10 stacks) — Torid, Phantasma, Tenet Cycron
  W = 0.4  [##############      ]  1.43x Q  ( 7.1% pool @ 10 stacks) — Vectis / Vulkar / Snipetron
  W = 0.5  [#############       ]  1.33x Q  ( 6.7% pool @ 10 stacks) — Laetum, Burston, Phenmor
  W = 1.0  [##########          ]  1.00x Q  ( 5.0% pool @ 10 stacks) — Lanka, Rubico, Nataruk, Akarius
```

| `W` Nativo | Mult. Humanoide `2÷(1+W)` | % da Piscina (10 Acúm.) | Padrão de Classe e Armas Representativas |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **Todas as Armas Corpo a Corpo** (**[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)**, **[Xoris](https://wfsim.app/weapons/Xoris)**, **[Harmonia](https://wfsim.app/weapons/Harmony)**, **[Ódio](https://wfsim.app/weapons/Hate)**, **[Okina Prime](https://wfsim.app/weapons/Okina_Prime)**), maioria das Arch-Armas (**[Grattler](https://wfsim.app/weapons/Grattler)**, **[Imperator Vandalizada](https://wfsim.app/weapons/Imperator_Vandal)**, **[Ayanga Kuva](https://wfsim.app/weapons/Kuva_Ayanga)**, **[Corvas Prime](https://wfsim.app/weapons/Corvas_Prime)**), feixes/lançadores sem bônus de ponto fraco (**[Amprex](https://wfsim.app/weapons/Amprex)**, **[Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith)**, **[Arca Plasmor Tenet](https://wfsim.app/weapons/Tenet_Arca_Plasmor)**, **[Ogris Kuva](https://wfsim.app/weapons/Kuva_Ogris)**, **[Tonkor Kuva](https://wfsim.app/weapons/Kuva_Tonkor)**, **[Envoy Tenet](https://wfsim.app/weapons/Tenet_Envoy)**, **[Stahlta](https://wfsim.app/weapons/Stahlta)**, **[Scourge Prime](https://wfsim.app/weapons/Scourge_Prime)**, **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)**, **[Atomos](https://wfsim.app/weapons/Atomos)**, **[Gammacor](https://wfsim.app/weapons/Gammacor)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**, **[Spectra Vandalizada](https://wfsim.app/weapons/Spectra_Vandal)**, **[Pox Coda](https://wfsim.app/weapons/Coda_Pox)**, **[Angstrum Prisma](https://wfsim.app/weapons/Prisma_Angstrum)**) |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | Rifles automáticos, escopetas, pistolas automáticas, armas de Sentinela (**[Torid](https://wfsim.app/weapons/Torid)**, **[Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)**, **[Strun Prime](https://wfsim.app/weapons/Strun_Prime)**, **[Felarx](https://wfsim.app/weapons/Felarx)**, **[Cedo Prime](https://wfsim.app/weapons/Cedo_Prime)**, **[Sobek Kuva](https://wfsim.app/weapons/Kuva_Sobek)**, **[Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma)**, **[Zarr Kuva](https://wfsim.app/weapons/Kuva_Zarr)**, **[Chakkhurr Kuva](https://wfsim.app/weapons/Kuva_Chakkhurr)**, **[Braton Prime](https://wfsim.app/weapons/Braton_Prime)**, **[Boltor Prime](https://wfsim.app/weapons/Boltor_Prime)**, **[Soma Prime](https://wfsim.app/weapons/Soma_Prime)**, **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)**, **[Ocucor](https://wfsim.app/weapons/Ocucor)**, **[Furis](https://wfsim.app/weapons/Furis)**, **[Toxocistas Duplas](https://wfsim.app/weapons/Dual_Toxocyst)**, **[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)**, **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**, **[Helstrum](https://wfsim.app/weapons/Helstrum)**) |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **Exatamente 6 rifles de precisão clássicos**: **[Vectis](https://wfsim.app/weapons/Vectis) / [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime)**, **[Vulkar](https://wfsim.app/weapons/Vulkar) / [Vulkar Quimérica](https://wfsim.app/weapons/Vulkar_Wraith)**, **[Snipetron](https://wfsim.app/weapons/Snipetron) / [Snipetron Vandalizada](https://wfsim.app/weapons/Snipetron_Vandal)** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | Rifles semi/rajada, pistolas de precisão, facas de arremesso (**[Phenmor](https://wfsim.app/weapons/Phenmor)**, **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)**, **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)**, **[Sybaris Prime](https://wfsim.app/weapons/Sybaris_Prime)**, **[Tiberon Prime](https://wfsim.app/weapons/Tiberon_Prime)**, **[Lenz](https://wfsim.app/weapons/Lenz)**, **[Ferrox](https://wfsim.app/weapons/Ferrox)**, **[Laetum](https://wfsim.app/weapons/Laetum)**, **[Lex Prime](https://wfsim.app/weapons/Lex_Prime)**, **[Sicarus Prime](https://wfsim.app/weapons/Sicarus_Prime)**, **[Knell Prime](https://wfsim.app/weapons/Knell_Prime)**, **[Plinx Tenet](https://wfsim.app/weapons/Tenet_Plinx)**, **[Catabolista Coda](https://wfsim.app/weapons/Coda_Catabolyst)**, **[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)**, **[Grimório](https://wfsim.app/weapons/Grimoire)**, **[Marelok](https://wfsim.app/weapons/Marelok)**, **[Mausolon](https://wfsim.app/weapons/Mausolon)**, **[Cyngas](https://wfsim.app/weapons/Cyngas)**) |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | Arcos, rifles de precisão/canhões elétricos de topo e exceções explosivas selecionadas (**[Lanka](https://wfsim.app/weapons/Lanka)**, **[Rubico](https://wfsim.app/weapons/Rubico) / [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)**, **[Perigale Prime](https://wfsim.app/weapons/Perigale_Prime)**, **[Opticor Vandalizada](https://wfsim.app/weapons/Opticor_Vandal)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)**, **[Pavor](https://wfsim.app/weapons/Dread)**, **[Paris Prime](https://wfsim.app/weapons/Paris_Prime)**, **[Cernos Prime](https://wfsim.app/weapons/Cernos_Prime)**, **[Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime)**, **[Cinta](https://wfsim.app/weapons/Cinta)**, **[Miter](https://wfsim.app/weapons/Miter)**, **[Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime)**, **[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)**) |

**Fatores de Ponto Fraco do Alvo `(V, A)`**:
* **Humanoides Padrão** (Artilheira Pesada, Tripulante, Thrax, Legacyte): `V = 1.0, A = 2.0` → diferença completa de `2×` entre `W = 0.0` e `W = 1.0`.
* **Demolidor Devorador**: `V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)` (todas as 5 faixas ficam dentro de 5% de `2.00 × Q`).
* **Babau Techrot e Acólitos**: Pulam a normalização → valor plano de **`1.00 × Q`** independentemente de `W`.

### Interação com Piscinas Elétricas de Acerto na Cabeça

Como o proc Elétrico forçado do Estágio 2 entra na piscina compartilhada como **acerto no corpo**:
1. Quebrar puxa temporariamente uma piscina Elétrica já ancorada na cabeça para `L = 1.0` (sementes anteriores na cabeça permanecem intactas).
2. Acertar **1 proc Elétrico comum na cabeça após a quebra** vira toda a piscina de volta para `L = 1 + AcertoNaCabeça%` — **amplificando até mesmo a enorme semente de quebra Magnética derivada de Escudo/Guarda Reforçada pelo seu bônus de Acerto na Cabeça**.

> [!BUILD]
> Para maximizar o dano de quebra Magnética contra Guarda Reforçada de Eximus no Percurso de Aço: quebre com uma arma de **`W = 0.0` ou `W = 0.2`** equipada com **`+Dano de Status` (`S²`)** e **`+Elétrico%`** (nunca empilhe `+Magnético%` esperando quebras maiores), e então acerte um proc Elétrico na cabeça se estiver usando **Precisão Letal**.

---

## 5. Exemplos de Cálculo Resolvidos

#### Quebra de Guarda Reforçada Passo a Passo: Laetum (W=0.5) do Básico até S² + Facção + Puxada na Cabeça Pós-Quebra

**Alvo**: Artilheira Pesada Corrompida Eximus Nv.50 do Percurso de Aço (sem armadura, Guarda Reforçada máxima **`103,623`**, `V=1, A=2`) com **10 acúmulos Magnéticos**.
**Arma Quebradora**: **[Laetum](https://wfsim.app/weapons/Laetum)** (`W = 0.5`, `+80%` Acerto na Cabeça, `+200%` Magnético).

1. **Fonte bruta**: `Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **Normalização de fraqueza**: `5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **Progressão camada por camada**:
   * **Sem mods** (sem Elétrico, sem S, sem Facção): Estágio 1 **`6,908`** · Tique Estágio 2 **`3,454`** (6 tiques = `20,724`; `+200%` Magnético e `+80%` cabeça têm efeito 0 aqui).
   * **`+165%` Elétrico**: Estágio 1 continua **`6,908`** · Tique Estágio 2 `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**.
   * **Adicionar `+90%` Dano de Status (`S = 1.9`)**: Estágio 1 **`13,126`** (`1× S`) · Tique Estágio 2 **`33,044`** (`1.9² = 3.61×` sobre `9,153`).
   * **Adicionar `+55%` Facção (`F = 1.55`)**: Estágio 1 **`20,345`** · Tique Estágio 2 **`79,387`** (`F²`).
   * **Com `900` de Armadura** (`51.96%` RD, `× 0.4804`): Estágio 1 **`9,774`** · Tique Estágio 2 **`38,138`**.
   * **Sem armadura + 1 proc Elétrico na cabeça pós-quebra (`L = 1.8`)**: A semente de quebra sozinha salta para **`142,897`/tique**.


#### Todas as 5 Faixas W Quebrando o Mesmo Escudo de Tripulante Nv.100 PA (Escudo Máx. 19,157 · 10 Acúm. · Q = 957.85)

| Faixa da Arma Quebradora | Norm `Q÷(1+W)` | Estágio 1 Limpo | Tique Elét. Limpo | `+165% Elét +90% S`: Estágio 1 | `+165% Elét +90% S`: Tique (`S²`) | Razão vs. `W=1.0` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**: **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** / **[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**: **[Torid](https://wfsim.app/weapons/Torid)** / **[Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron)** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**: **[Vectis Prime](https://wfsim.app/weapons/Vectis_Prime)** / **[Vulkar Quimérica](https://wfsim.app/weapons/Vulkar_Wraith)** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**: **[Laetum](https://wfsim.app/weapons/Laetum)** / **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**: **[Lanka](https://wfsim.app/weapons/Lanka)** / **[Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)** / **[Nataruk](https://wfsim.app/weapons/Nataruk)** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

Verificações pontuais por nível e 1 acúmulo: **[Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)** (`W = 0`, 10 acúmulos) bate `806` no Nv.80 (`16,128` escudo), `661` com `-18%` de **Shield Disruption** (`13,225`), `958` no Nv.100 (`19,157`) e `1,097` no Nv.120 (`21,948`). Com 1 acúmulo em um Tripulante de `14,789` de escudo (`Q = 73.95`), **[Gammacor](https://wfsim.app/weapons/Gammacor)** (`W = 0`) bate **`74`** vs **[Lanka](https://wfsim.app/weapons/Lanka)** (`W = 1.0`) **`37`** (e `92` vs `46` em um Tripulante de Elite de `18,486` de escudo).


#### Comparando Classes de Alvos (Humanoide vs. Demolidor Devorador vs. Babau/Acólito · Piscina 100k · 900 Armadura)

**Configuração**: `100,000` Escudo/Guarda Reforçada, 10 acúmulos Magnéticos (`Q = 5,000`), `+165%` Elétrico, `+90%` Dano de Status (`S = 1.9`), `+55%` Facção (`1.55`), `+80%` Cabeça (`L = 1.8`), `900` Armadura (`× 0.4804`).

| Classe do Alvo `(V, A)` | Arma `W` | Norm | Estágio 1 (Pós-Armadura) | Tique Estágio 2 (Corpo) | Puxada na Cabeça Pós-Quebra (`L=1.8`) |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Humanoide Padrão** (`V=1.0, A=2.0`) | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| Mesmo | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| Mesmo | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **Demolidor Devorador** (`V=0.05, A=2.0`) | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **Babau Techrot / Acólitos** (`1.0 × Q`) | Qualquer `W` | 5,000 *(×1)* | **7,074** | **27,603** | **49,686** |


---

## 6. Comparação de Referência Rápida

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

## 7. Mitos Comuns vs. Realidade

> [!MYTH]
> **Myth**: A quebra Magnética sempre causa 3%/acúmulo do Escudo/Guarda Reforçada máximos, de forma idêntica em todas as armas.
> **Reality**: O coeficiente base é **0.5%/acúmulo**, dividido por `1 + max(W, 0) × V` e multiplicado pelo fator do alvo `A`. Em humanoides (`2 ÷ (1 + W)`), **armas com `W = 0` (todas as Corpo a Corpo, [Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor)) causam 2×** o dano de quebra de **armas com `W = 1.0` ([Lanka](https://wfsim.app/weapons/Lanka), [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime))**.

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

## Appendix: Complete Weapon Native Weakpoint (W) Index

### W = 0.0 (Humanoid net 2.00× · 87 non-melee + all 229 melee)

[Adarza Claws](https://wfsim.app/weapons/Adarza_Claws), [Aegrit](https://wfsim.app/weapons/Aegrit), [Afentis](https://wfsim.app/weapons/Afentis), [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime), [Amprex](https://wfsim.app/weapons/Amprex), [Angstrum](https://wfsim.app/weapons/Angstrum), [Angstrum Prisma](https://wfsim.app/weapons/Prisma_Angstrum), [Arca Plasmor](https://wfsim.app/weapons/Arca_Plasmor), [Arca Plasmor Tenet](https://wfsim.app/weapons/Tenet_Arca_Plasmor), [Arco de Ártemis](https://wfsim.app/weapons/Artemis_Bow), [Atomos](https://wfsim.app/weapons/Atomos), [Bastão de Ferro](https://wfsim.app/weapons/Iron_Staff), [Cantiga](https://wfsim.app/weapons/Cantare), [Castanas](https://wfsim.app/weapons/Castanas), [Castanas Sancti](https://wfsim.app/weapons/Sancti_Castanas), [Chesa Claws](https://wfsim.app/weapons/Chesa_Claws), [Chicote Afiado](https://wfsim.app/weapons/Whipclaw), [Clones das Sombras](https://wfsim.app/weapons/Shadow_Clones), [Crescent Claws](https://wfsim.app/weapons/Crescent_Claws), [Desconstrutora](https://wfsim.app/weapons/Deconstructor), [Desconstrutora Prime](https://wfsim.app/weapons/Deconstructor_Prime), [Destrutora de Núcleo](https://wfsim.app/weapons/Corecracker), [Disparador da Incandescência](https://wfsim.app/weapons/Balefire_Charger), [Diwata](https://wfsim.app/weapons/Diwata), [Embolista](https://wfsim.app/weapons/Embolist), [Envoy Tenet](https://wfsim.app/weapons/Tenet_Envoy), [Exergis](https://wfsim.app/weapons/Exergis), [Gammacor](https://wfsim.app/weapons/Gammacor), [Gammacor Synoid](https://wfsim.app/weapons/Synoid_Gammacor), [Garras da Garuda](https://wfsim.app/weapons/Garuda_Talons), [Garras da Garuda Prime](https://wfsim.app/weapons/Garuda_Prime_Talons), [Garras da Valkyr](https://wfsim.app/weapons/Valkyr_Talons), [Garras Sombrias](https://wfsim.app/weapons/Shadow_Claws), [Glória](https://wfsim.app/weapons/Glory), [Helminth Claws](https://wfsim.app/weapons/Helminth_Claws), [Huras Claws](https://wfsim.app/weapons/Huras_Claws), [Ignis](https://wfsim.app/weapons/Ignis), [Ignis Quimérica](https://wfsim.app/weapons/Ignis_Wraith), [Javlok](https://wfsim.app/weapons/Javlok), [Kompressa](https://wfsim.app/weapons/Kompressa), [Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime), [Kulstar](https://wfsim.app/weapons/Kulstar), [Lizzie](https://wfsim.app/weapons/Lizzie), [Lâmina Exaltada](https://wfsim.app/weapons/Exalted_Blade), [Medjay Claws](https://wfsim.app/weapons/Medjay_Claws), [Noctua](https://wfsim.app/weapons/Noctua), [Nukor](https://wfsim.app/weapons/Nukor), [Nukor Kuva](https://wfsim.app/weapons/Kuva_Nukor), [Ogris](https://wfsim.app/weapons/Ogris), [Ogris Kuva](https://wfsim.app/weapons/Kuva_Ogris), [Pacificadoras](https://wfsim.app/weapons/Regulators), [Panzer Claws](https://wfsim.app/weapons/Panzer_Claws), [Penta](https://wfsim.app/weapons/Penta), [Penta Carmesim](https://wfsim.app/weapons/Carmine_Penta), [Penta Secura](https://wfsim.app/weapons/Secura_Penta), [Pharaoh Claws](https://wfsim.app/weapons/Pharaoh_Claws), [Pixia Dex](https://wfsim.app/weapons/Dex_Pixia), [Pox](https://wfsim.app/weapons/Pox), [Pox Coda](https://wfsim.app/weapons/Coda_Pox), [Punhos do Deslizamento de Terra](https://wfsim.app/weapons/Landslide_Fists), [Purgator 1](https://wfsim.app/weapons/Purgator_1), [Raksa Claws](https://wfsim.app/weapons/Raksa_Claws), [Sabre Estilhaçado](https://wfsim.app/weapons/Shattered_Lash), [Sahasa Claws](https://wfsim.app/weapons/Sahasa_Claws), [Scourge](https://wfsim.app/weapons/Scourge), [Scourge Prime](https://wfsim.app/weapons/Scourge_Prime), [Scyotid](https://wfsim.app/weapons/Scyotid), [Seer](https://wfsim.app/weapons/Seer), [Seer Kuva](https://wfsim.app/weapons/Kuva_Seer), [Simulor](https://wfsim.app/weapons/Simulor), [Simulor Synoid](https://wfsim.app/weapons/Synoid_Simulor), [Sly Claws](https://wfsim.app/weapons/Sly_Claws), [Smeeta Claws](https://wfsim.app/weapons/Smeeta_Claws), [Spectra](https://wfsim.app/weapons/Spectra), [Spectra Vandalizada](https://wfsim.app/weapons/Spectra_Vandal), [Stahlta](https://wfsim.app/weapons/Stahlta), [Staticor](https://wfsim.app/weapons/Staticor), [Stug](https://wfsim.app/weapons/Stug), [Sunika Claws](https://wfsim.app/weapons/Sunika_Claws), [Talons](https://wfsim.app/weapons/Talons), [Tonkor](https://wfsim.app/weapons/Tonkor), [Tonkor Kuva](https://wfsim.app/weapons/Kuva_Tonkor), [Vasca Claws](https://wfsim.app/weapons/Vasca_Claws), [Venari Claws](https://wfsim.app/weapons/Venari_Claws), [Venari Prime Claws](https://wfsim.app/weapons/Venari_Prime_Claws), [Vendaval Desértico](https://wfsim.app/weapons/Desert_Wind), [Vizier Claws](https://wfsim.app/weapons/Vizier_Claws)

### W = 0.2 (Humanoid net 1.67× · 214 non-melee)

[Aeolak](https://wfsim.app/weapons/Aeolak), [Afuris](https://wfsim.app/weapons/Afuris), [Afuris Prime](https://wfsim.app/weapons/Afuris_Prime), [Akbronco](https://wfsim.app/weapons/Akbronco), [Akbronco Prime](https://wfsim.app/weapons/Akbronco_Prime), [Akjagara](https://wfsim.app/weapons/Akjagara), [Akjagara Prime](https://wfsim.app/weapons/Akjagara_Prime), [Aksomati](https://wfsim.app/weapons/Aksomati), [Aksomati Prime](https://wfsim.app/weapons/Aksomati_Prime), [Akstiletto](https://wfsim.app/weapons/Akstiletto), [Akstiletto Prime](https://wfsim.app/weapons/Akstiletto_Prime), [Akzani](https://wfsim.app/weapons/Akzani), [Alternox](https://wfsim.app/weapons/Alternox), [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime), [Arbucep](https://wfsim.app/weapons/Arbucep), [Argonak](https://wfsim.app/weapons/Argonak), [Artax](https://wfsim.app/weapons/Artax), [Astilla](https://wfsim.app/weapons/Astilla), [Astilla Prime](https://wfsim.app/weapons/Astilla_Prime), [AX-52](https://wfsim.app/weapons/AX-52), [Ayanga Kuva](https://wfsim.app/weapons/Kuva_Ayanga), [Azima](https://wfsim.app/weapons/Azima), [Basmu](https://wfsim.app/weapons/Basmu), [Bassocisto Coda](https://wfsim.app/weapons/Coda_Bassocyst), [Battacor](https://wfsim.app/weapons/Battacor), [Baza](https://wfsim.app/weapons/Baza), [Baza Prime](https://wfsim.app/weapons/Baza_Prime), [Boar](https://wfsim.app/weapons/Boar), [Boar Prime](https://wfsim.app/weapons/Boar_Prime), [Boltor](https://wfsim.app/weapons/Boltor), [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime), [Boltor Telos](https://wfsim.app/weapons/Telos_Boltor), [Brakk](https://wfsim.app/weapons/Brakk), [Brakk Kuva](https://wfsim.app/weapons/Kuva_Brakk), [Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma), [Braton](https://wfsim.app/weapons/Braton), [Braton Prime](https://wfsim.app/weapons/Braton_Prime), [Braton Vandalizada](https://wfsim.app/weapons/Braton_Vandal), [Braton-MK1](https://wfsim.app/weapons/MK1-Braton), [Bronco](https://wfsim.app/weapons/Bronco), [Bronco Prime](https://wfsim.app/weapons/Bronco_Prime), [Bubônico](https://wfsim.app/weapons/Bubonico), [Bubônico Coda](https://wfsim.app/weapons/Coda_Bubonico), [Buzlok](https://wfsim.app/weapons/Buzlok), [Cedo](https://wfsim.app/weapons/Cedo), [Cedo Prime](https://wfsim.app/weapons/Cedo_Prime), [Cestra](https://wfsim.app/weapons/Cestra), [Cestras Duplas](https://wfsim.app/weapons/Dual_Cestra), [Cestras Duplas Secura](https://wfsim.app/weapons/Secura_Dual_Cestra), [Chakkhurr Kuva](https://wfsim.app/weapons/Kuva_Chakkhurr), [Convectrix](https://wfsim.app/weapons/Convectrix), [Corinth](https://wfsim.app/weapons/Corinth), [Corinth Prime](https://wfsim.app/weapons/Corinth_Prime), [Cortege](https://wfsim.app/weapons/Cortege), [Corvas](https://wfsim.app/weapons/Corvas), [Corvas Prime](https://wfsim.app/weapons/Corvas_Prime), [Cryotra](https://wfsim.app/weapons/Cryotra), [Cyanex](https://wfsim.app/weapons/Cyanex), [Cycron](https://wfsim.app/weapons/Cycron), [Cycron Tenet](https://wfsim.app/weapons/Tenet_Cycron), [Decurions Duplas](https://wfsim.app/weapons/Dual_Decurion), [Decurions Duplas Prisma](https://wfsim.app/weapons/Prisma_Dual_Decurions), [Dera](https://wfsim.app/weapons/Dera), [Dera Vandalizada](https://wfsim.app/weapons/Dera_Vandal), [Detron](https://wfsim.app/weapons/Detron), [Detron Mara](https://wfsim.app/weapons/Mara_Detron), [Detron Tenet](https://wfsim.app/weapons/Tenet_Detron), [Diplos Tenet](https://wfsim.app/weapons/Tenet_Diplos), [Drakgoon](https://wfsim.app/weapons/Drakgoon), [Drakgoon Kuva](https://wfsim.app/weapons/Kuva_Drakgoon), [EFV-5 Júpiter](https://wfsim.app/weapons/EFV-5_Jupiter), [Enkaus](https://wfsim.app/weapons/Enkaus), [Epitaph](https://wfsim.app/weapons/Epitaph), [Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime), [Euphona Prime](https://wfsim.app/weapons/Euphona_Prime), [Felarx](https://wfsim.app/weapons/Felarx), [Fluctus](https://wfsim.app/weapons/Fluctus), [Fulmin](https://wfsim.app/weapons/Fulmin), [Fulmin Prime](https://wfsim.app/weapons/Fulmin_Prime), [Furis](https://wfsim.app/weapons/Furis), [Furis Dex](https://wfsim.app/weapons/Dex_Furis), [Furis-MK1](https://wfsim.app/weapons/MK1-Furis), [Glaxion](https://wfsim.app/weapons/Glaxion), [Glaxion Tenet](https://wfsim.app/weapons/Tenet_Glaxion), [Glaxion Vandalizada](https://wfsim.app/weapons/Glaxion_Vandal), [Gorgon](https://wfsim.app/weapons/Gorgon), [Gorgon Prisma](https://wfsim.app/weapons/Prisma_Gorgon), [Gorgon Quimérica](https://wfsim.app/weapons/Gorgon_Wraith), [Gotva Prime](https://wfsim.app/weapons/Gotva_Prime), [Grakata](https://wfsim.app/weapons/Grakata), [Grakata Prisma](https://wfsim.app/weapons/Prisma_Grakata), [Grakatas Gêmeas](https://wfsim.app/weapons/Twin_Grakatas), [Grattler](https://wfsim.app/weapons/Grattler), [Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler), [Gremlins Gêmeas](https://wfsim.app/weapons/Twin_Gremlins), [Gremlins Gêmeas Prisma](https://wfsim.app/weapons/Prisma_Twin_Gremlins), [Harpak](https://wfsim.app/weapons/Harpak), [Hek](https://wfsim.app/weapons/Hek), [Hek Kuva](https://wfsim.app/weapons/Kuva_Hek), [Hek Vaykor](https://wfsim.app/weapons/Vaykor_Hek), [Helstrum](https://wfsim.app/weapons/Helstrum), [Hema](https://wfsim.app/weapons/Hema), [Hema Coda](https://wfsim.app/weapons/Coda_Hema), [Higasa](https://wfsim.app/weapons/Higasa), [Hind](https://wfsim.app/weapons/Hind), [Hind Kuva](https://wfsim.app/weapons/Kuva_Hind), [Hystrix](https://wfsim.app/weapons/Hystrix), [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime), [Imperator](https://wfsim.app/weapons/Imperator), [Imperator Vandalizada](https://wfsim.app/weapons/Imperator_Vandal), [Karak](https://wfsim.app/weapons/Karak), [Karak Kuva](https://wfsim.app/weapons/Kuva_Karak), [Karak Quimérica](https://wfsim.app/weapons/Karak_Wraith), [Kohm](https://wfsim.app/weapons/Kohm), [Kohm Kuva](https://wfsim.app/weapons/Kuva_Kohm), [Kohmak](https://wfsim.app/weapons/Kohmak), [Kohmaks Gêmeas](https://wfsim.app/weapons/Twin_Kohmak), [Komorex](https://wfsim.app/weapons/Komorex), [Larkspur](https://wfsim.app/weapons/Larkspur), [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime), [Mandonel](https://wfsim.app/weapons/Mandonel), [Morgha](https://wfsim.app/weapons/Morgha), [Multron](https://wfsim.app/weapons/Multron), [Nagantaka](https://wfsim.app/weapons/Nagantaka), [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime), [Ocucor](https://wfsim.app/weapons/Ocucor), [Panthera](https://wfsim.app/weapons/Panthera), [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime), [Paracyst](https://wfsim.app/weapons/Paracyst), [Phaedra](https://wfsim.app/weapons/Phaedra), [Phage](https://wfsim.app/weapons/Phage), [Phantasma](https://wfsim.app/weapons/Phantasma), [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime), [Pyrana](https://wfsim.app/weapons/Pyrana), [Pyrana Prime](https://wfsim.app/weapons/Pyrana_Prime), [Quanta](https://wfsim.app/weapons/Quanta), [Quanta Mutalista](https://wfsim.app/weapons/Mutalist_Quanta), [Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta), [Quanta Vandalizada](https://wfsim.app/weapons/Quanta_Vandal), [Quartakk](https://wfsim.app/weapons/Quartakk), [Quartakk Kuva](https://wfsim.app/weapons/Kuva_Quartakk), [Quatz](https://wfsim.app/weapons/Quatz), [Rajada a Laser](https://wfsim.app/weapons/Burst_Laser), [Rajada a Laser Prime](https://wfsim.app/weapons/Burst_Laser_Prime), [Rajada a Laser Prisma](https://wfsim.app/weapons/Prisma_Burst_Laser), [Rauta](https://wfsim.app/weapons/Rauta), [Rauta Prime](https://wfsim.app/weapons/Rauta_Prime), [Reconifex](https://wfsim.app/weapons/Reconifex), [Rifle a Laser](https://wfsim.app/weapons/Laser_Rifle), [Rifle a Laser Prime](https://wfsim.app/weapons/Prime_Laser_Rifle), [Rifle de Fluxo](https://wfsim.app/weapons/Flux_Rifle), [Rifle de Fluxo Tenet](https://wfsim.app/weapons/Tenet_Flux_Rifle), [Rifle Deth](https://wfsim.app/weapons/Deth_Machine_Rifle), [Rifle Deth Prime](https://wfsim.app/weapons/Deth_Machine_Rifle_Prime), [Roggas Gêmeas](https://wfsim.app/weapons/Twin_Rogga), [Sagek Prime](https://wfsim.app/weapons/Sagek_Prime), [Shedu](https://wfsim.app/weapons/Shedu), [Sobek](https://wfsim.app/weapons/Sobek), [Sobek Kuva](https://wfsim.app/weapons/Kuva_Sobek), [Soma](https://wfsim.app/weapons/Soma), [Soma Prime](https://wfsim.app/weapons/Soma_Prime), [Sonicor](https://wfsim.app/weapons/Sonicor), [Spirex Tenet](https://wfsim.app/weapons/Tenet_Spirex), [Sporothrix](https://wfsim.app/weapons/Sporothrix), [Sporothrix Coda](https://wfsim.app/weapons/Coda_Sporothrix), [Stinger](https://wfsim.app/weapons/Stinger), [Stradavar](https://wfsim.app/weapons/Stradavar), [Stradavar Prime](https://wfsim.app/weapons/Stradavar_Prime), [Strun](https://wfsim.app/weapons/Strun), [Strun Prime](https://wfsim.app/weapons/Strun_Prime), [Strun Quimérica](https://wfsim.app/weapons/Strun_Wraith), [Strun-MK1](https://wfsim.app/weapons/MK1-Strun), [Stubba](https://wfsim.app/weapons/Stubba), [Stubbas Gêmeas Kuva](https://wfsim.app/weapons/Kuva_Twin_Stubbas), [Supra](https://wfsim.app/weapons/Supra), [Supra Vandalizada](https://wfsim.app/weapons/Supra_Vandal), [Synapse](https://wfsim.app/weapons/Synapse), [Synapse Coda](https://wfsim.app/weapons/Coda_Synapse), [Tazicor](https://wfsim.app/weapons/Tazicor), [Tenora](https://wfsim.app/weapons/Tenora), [Tenora Prime](https://wfsim.app/weapons/Tenora_Prime), [Tetra](https://wfsim.app/weapons/Tetra), [Tetra Prisma](https://wfsim.app/weapons/Prisma_Tetra), [Tetra Tenet](https://wfsim.app/weapons/Tenet_Tetra), [Tigris](https://wfsim.app/weapons/Tigris), [Tigris Prime](https://wfsim.app/weapons/Tigris_Prime), [Tigris Sancti](https://wfsim.app/weapons/Sancti_Tigris), [Torid](https://wfsim.app/weapons/Torid), [Toxocistas Duplas](https://wfsim.app/weapons/Dual_Toxocyst), [Trumna](https://wfsim.app/weapons/Trumna), [Trumna Prime](https://wfsim.app/weapons/Trumna_Prime), [Tórxicas Duplas Coda](https://wfsim.app/weapons/Dual_Coda_Torxica), [Vadarya Prime](https://wfsim.app/weapons/Vadarya_Prime), [Varredora](https://wfsim.app/weapons/Sweeper), [Varredora Prime](https://wfsim.app/weapons/Sweeper_Prime), [Velocitus](https://wfsim.app/weapons/Velocitus), [Velox](https://wfsim.app/weapons/Velox), [Velox Prime](https://wfsim.app/weapons/Velox_Prime), [Verglas](https://wfsim.app/weapons/Verglas), [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime), [Vesper 77](https://wfsim.app/weapons/Vesper_77), [Vinquibus](https://wfsim.app/weapons/vinquibus), [Viper](https://wfsim.app/weapons/Viper), [Viper Quimérica](https://wfsim.app/weapons/Viper_Wraith), [Vipers Gêmeas](https://wfsim.app/weapons/Twin_Vipers), [Vipers Gêmeas Quiméricas](https://wfsim.app/weapons/Twin_Vipers_Wraith), [Vondar](https://wfsim.app/weapons/Vondar), [Vulklok](https://wfsim.app/weapons/Vulklok), [Zarr](https://wfsim.app/weapons/Zarr), [Zarr Kuva](https://wfsim.app/weapons/Kuva_Zarr), [Zenith](https://wfsim.app/weapons/Zenith), [Zhuge](https://wfsim.app/weapons/Zhuge), [Zhuge Prime](https://wfsim.app/weapons/Zhuge_Prime), [Zymos](https://wfsim.app/weapons/Zymos)

### W = 0.4 (Humanoid net 1.43× · 6 non-melee)

[Snipetron](https://wfsim.app/weapons/Snipetron), [Snipetron Vandalizada](https://wfsim.app/weapons/Snipetron_Vandal), [Vectis](https://wfsim.app/weapons/Vectis), [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime), [Vulkar](https://wfsim.app/weapons/Vulkar), [Vulkar Quimérica](https://wfsim.app/weapons/Vulkar_Wraith)

### W = 0.5 (Humanoid net 1.33× · 89 non-melee)

[Acrid](https://wfsim.app/weapons/Acrid), [Akbolto](https://wfsim.app/weapons/Akbolto), [Akbolto Prime](https://wfsim.app/weapons/Akbolto_Prime), [Akbolto Telos](https://wfsim.app/weapons/Telos_Akbolto), [Aklato](https://wfsim.app/weapons/Aklato), [Aklex](https://wfsim.app/weapons/Aklex), [Aklex Prime](https://wfsim.app/weapons/Aklex_Prime), [Akmagnus](https://wfsim.app/weapons/Akmagnus), [Akmagnus Prime](https://wfsim.app/weapons/Akmagnus_Prime), [Aksondol](https://wfsim.app/weapons/Aksondol), [Akvasto](https://wfsim.app/weapons/Akvasto), [Akvasto Prime](https://wfsim.app/weapons/Akvasto_Prime), [Ambassador](https://wfsim.app/weapons/Ambassador), [Arca Scisco](https://wfsim.app/weapons/Arca_Scisco), [Athodai](https://wfsim.app/weapons/Athodai), [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime), [Attica](https://wfsim.app/weapons/Attica), [Ballistica](https://wfsim.app/weapons/Ballistica), [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime), [Ballistica Rakta](https://wfsim.app/weapons/Rakta_Ballistica), [Bolto](https://wfsim.app/weapons/Bolto), [Burston](https://wfsim.app/weapons/Burston), [Burston Prime](https://wfsim.app/weapons/Burston_Prime), [Catabolista](https://wfsim.app/weapons/Catabolyst), [Catabolista Coda](https://wfsim.app/weapons/Coda_Catabolyst), [Cyngas](https://wfsim.app/weapons/Cyngas), [Desespero](https://wfsim.app/weapons/Despair), [EFV-8 Marte](https://wfsim.app/weapons/EFV-8_Mars), [Ferrox](https://wfsim.app/weapons/Ferrox), [Ferrox Tenet](https://wfsim.app/weapons/Tenet_Ferrox), [Fusilai](https://wfsim.app/weapons/Fusilai), [Grimório](https://wfsim.app/weapons/Grimoire), [Grinlok](https://wfsim.app/weapons/Grinlok), [Grinlok Prisma](https://wfsim.app/weapons/Prisma_Grinlok), [Haalvu](https://wfsim.app/weapons/Haalvu), [Hikou](https://wfsim.app/weapons/Hikou), [Hikou Prime](https://wfsim.app/weapons/Hikou_Prime), [Knell](https://wfsim.app/weapons/Knell), [Knell Prime](https://wfsim.app/weapons/Knell_Prime), [Kraken](https://wfsim.app/weapons/Kraken), [Kraken Kuva](https://wfsim.app/weapons/Kuva_Kraken), [Kunai](https://wfsim.app/weapons/Kunai), [Kunai-MK1](https://wfsim.app/weapons/MK1-Kunai), [Laetum](https://wfsim.app/weapons/Laetum), [Lato](https://wfsim.app/weapons/Lato), [Lato Prime](https://wfsim.app/weapons/Lato_Prime), [Lato Vandalizada](https://wfsim.app/weapons/Lato_Vandal), [Latron](https://wfsim.app/weapons/Latron), [Latron Prime](https://wfsim.app/weapons/Latron_Prime), [Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith), [Lenz](https://wfsim.app/weapons/Lenz), [Lenz Prisma](https://wfsim.app/weapons/Prisma_Lenz), [Lex](https://wfsim.app/weapons/Lex), [Lex Prime](https://wfsim.app/weapons/Lex_Prime), [Magnus](https://wfsim.app/weapons/Magnus), [Magnus Prime](https://wfsim.app/weapons/Magnus_Prime), [Marelok](https://wfsim.app/weapons/Marelok), [Marelok Vaykor](https://wfsim.app/weapons/Vaykor_Marelok), [Mausolon](https://wfsim.app/weapons/Mausolon), [Onos](https://wfsim.app/weapons/Onos), [Pandero](https://wfsim.app/weapons/Pandero), [Pandero Prime](https://wfsim.app/weapons/Pandero_Prime), [Phenmor](https://wfsim.app/weapons/Phenmor), [Plinx](https://wfsim.app/weapons/Plinx), [Plinx Tenet](https://wfsim.app/weapons/Tenet_Plinx), [Quellor](https://wfsim.app/weapons/Quellor), [Riot-848](https://wfsim.app/weapons/Riot-848), [Sepulcrum](https://wfsim.app/weapons/Sepulcrum), [Sicarus](https://wfsim.app/weapons/Sicarus), [Sicarus Prime](https://wfsim.app/weapons/Sicarus_Prime), [Spira](https://wfsim.app/weapons/Spira), [Spira Prime](https://wfsim.app/weapons/Spira_Prime), [Steflos](https://wfsim.app/weapons/Steflos), [Steflos Prime](https://wfsim.app/weapons/Steflos_Prime), [Sybaris](https://wfsim.app/weapons/Sybaris), [Sybaris Dex](https://wfsim.app/weapons/Dex_Sybaris), [Sybaris Prime](https://wfsim.app/weapons/Sybaris_Prime), [Thornbak](https://wfsim.app/weapons/Thornbak), [Tiberon](https://wfsim.app/weapons/Tiberon), [Tiberon Prime](https://wfsim.app/weapons/Tiberon_Prime), [Tysis](https://wfsim.app/weapons/Tysis), [Tysis Coda](https://wfsim.app/weapons/Coda_Tysis), [Vasto](https://wfsim.app/weapons/Vasto), [Vasto Prime](https://wfsim.app/weapons/Vasto_Prime), [Veldt](https://wfsim.app/weapons/Veldt), [Zakti](https://wfsim.app/weapons/Zakti), [Zakti Prime](https://wfsim.app/weapons/Zakti_Prime), [Zylok](https://wfsim.app/weapons/Zylok), [Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)

### W = 1.0 (Humanoid net 1.00× · 27 non-melee)

[Acceltra](https://wfsim.app/weapons/Acceltra), [Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime), [Akarius](https://wfsim.app/weapons/Akarius), [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime), [Cernos](https://wfsim.app/weapons/Cernos), [Cernos Mutalista](https://wfsim.app/weapons/Mutalist_Cernos), [Cernos Prime](https://wfsim.app/weapons/Cernos_Prime), [Cernos Probóscide](https://wfsim.app/weapons/Proboscis_Cernos), [Cernos Rakta](https://wfsim.app/weapons/Rakta_Cernos), [Cinta](https://wfsim.app/weapons/Cinta), [Daikyu](https://wfsim.app/weapons/Daikyu), [Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime), [Lanka](https://wfsim.app/weapons/Lanka), [Liturgia](https://wfsim.app/weapons/Evensong), [Miter](https://wfsim.app/weapons/Miter), [Nunchasa](https://wfsim.app/weapons/Nunchasa), [Opticor](https://wfsim.app/weapons/Opticor), [Opticor Vandalizada](https://wfsim.app/weapons/Opticor_Vandal), [Paris](https://wfsim.app/weapons/Paris), [Paris Prime](https://wfsim.app/weapons/Paris_Prime), [Paris-MK1](https://wfsim.app/weapons/MK1-Paris), [Pavor](https://wfsim.app/weapons/Dread), [Perigale](https://wfsim.app/weapons/Perigale), [Perigale Prime](https://wfsim.app/weapons/Perigale_Prime), [Rubico](https://wfsim.app/weapons/Rubico), [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime), [Vulcax](https://wfsim.app/weapons/Vulcax)

### W = 1.5 (Humanoid net 0.80× · 1 non-melee)

[Neutralizador](https://wfsim.app/weapons/Neutralizer)

