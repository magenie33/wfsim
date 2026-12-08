# Golpes Extras e IPS Oculto

:::infobox
O Que Faz | Gera uma **instância secundária separada de dano** ao lado de cada acerto não letal, com seu próprio número e rolagem de status
Escada de Facção | Acerto da Arma **`F¹`** → Golpe Extra **`F²`** → DoT do Golpe Extra **`F³`** (**Sussurro de Xata via Explosivo** atinge **`F³`** direto)
Regra da Base do DoT | Golpes Extras com dano substituem `Base Modificada` (**todos os elementos entram na base do DoT**); dano `0` (**Debilitação**) volta à base do gatilho
Fontes de Parêntese | **Laceração Tóxica** → **IPS oculto** da arma (`271` modos) · **Sussurro de Xata** → direto do projétil · **Munição Elemental** → cópia exata do acerto
Espaço de Munição Elemental | Todas as **6** fontes disputam **1 espaço/arma** (`Max > Medium > Low`); suprimidas em **Formas Encarnadas**
Armadilha de Crédito de Abate | Golpes Extras de script não carregam **proxy de acerto em ponto fraco** — golpes finais pulam **Precisão Letal**, **Galv. Scope** e **Recuo Estratégico**
:::

> [!TLDR] Resumo Rápido — 5 Regras que Mudam Como Você Monta Golpes Extras
> * **Dano de Facção aplica três vezes (`F³`)**: Como o Golpe Extra multiplica um acerto finalizado `F¹` por `F` novamente (`F²`) e substitui a `Base Modificada` para seu DoT forçado (`F³`), **Rugido Fortificante + Primed Bane (`F = 2.55`) escala DoTs de Golpes Extras em `16.58×`** — e todo mod elemental na sua arma (até Glacial ou Radioativo) passa a alimentar essa base de DoT.
> * **Laceração Tóxica lê painéis físicos ocultos em armas de projétil**: Em **271 modos de arma**, o painel de comportamento no nível da arma discorda do cartão do projétil. Na **Akarius Prime** (cartão `100% Colisivo`, oculto `10/80/10`), equipar **`+120% Perfurante`** adiciona `0%` ao foguete, mas aumenta a **Laceração Tóxica** em **`+34.3%`**.
> * **Sussurro de Xata é o único Golpe Extra que duplica Acertos na Cabeça E dispara via Explosivo**: Ele lê painéis de impacto direto do projétil (evitando o IPS oculto da **Laceração Tóxica**), dispara em toda detonação **Explosiva** de 5 m em **`F³`** com os elementos restaurados da arma e limita-se a 1 proc Void por acerto.
> * **Todos os 6 bônus de Munição Elemental disputam 1 espaço e param em Formas Encarnadas**: **Caminho da Seda** (`Max`) sobrescreve **Municiamento / Runa Daemonium / Sangodae / Gastroparesia** (`Medium`), que sobrescrevem **Reconifex** (`Low`). Nenhum funciona em Formas Encarnadas — exceto a **Cadência de Tiro `+30% × Força` da Runa Daemonium**, que permanece ativa em ambos os casos.
> * **Duplicação (Armas Brancas) e Influência (Armas Brancas) leem snapshots opostos**: **Duplicação (Armas Brancas)** repete o snapshot Pré-CO (**`0%` Condition Overload**, apenas críticos amarelos exatos de Tier 1); **Influência (Armas Brancas)** propaga o acerto primário Pós-CO em `20 m` (**DoTs de base completa `F³`** mesmo em procs forçados de postura com `0%` de fatia).

## Fórmulas Principais {#key-formulas}

| Mecânica | Fórmula / Constante | Escopo e Exceções |
| --- | --- | --- |
| **Golpe Extra de Habilidade** | `GolpeExtra = AcertoGatilho × Fatia × CorrParêntese × SegundaParte × F` | `AcertoGatilho` carrega `F¹`, logo Golpe Extra é **`F²`**; só **Sussurro de Xata** mantém `SegundaParte`, os demais travam em `1×` |
| **Escada de Facção** | `Acerto da Arma F¹ → Golpe Extra F² → DoT do Golpe Extra F³` | `F = 1 + ModDeFacção + Rugido Fortificante`; **Sussurro de Xata via Explosivo** atinge **`F³`** no acerto Void direto |
| **Tique de DoT de Golpe Extra** | `TiqueDoT = 0.5 × GolpeExtra × (1 + ElemCorresp%) × S × F` | Golpes Extras com dano substituem `BaseModificada`; dano `0` (**Debilitação (Armas Primárias)**) volta à `BaseModificada` do gatilho (ainda `F³`) |
| **Fonte do Parêntese** | `Cartão = 1 + ΣE + Σ(w_card × m_k)` vs `Oculto = 1 + ΣE + Σ(w_hidden × m_k)` | **Munição Elemental** copia o acerto (`1`); **Sussurro de Xata** lê direto do projétil; **Laceração Tóxica** lê comportamento oculto (`271` modos) |
| **Duplicação (Armas Brancas)** | Crítico amarelo Tier-1 repete snapshot Pré-CO: **`0% CO`**, acerto `F¹` / DoT `F²` | Nova rolagem de crítico e status; não pode acionar Laceração Tóxica, Sussurro de Xata ou Influência (Armas Brancas) |
| **Influência (Armas Brancas)** | Propagação de `20 m` do acerto Pós-CO no hospedeiro: acerto `F₁·F₂` / DoT `F₁·F₂²` (**`F³`** mesma facção) | Propaga todos os 10 procs elementais; procs forçados de fatia `0%` causam `0` direto mas DoT de base completa |

---

## 1. Leis Unificadas de Todo Golpe Extra {#overview}

Bônus elementais comuns (como **Eletrocussão Aliada**) somam-se ao conjunto de mods da arma. Um **Golpe Extra** gera uma **instância secundária separada de dano** ao lado de qualquer acerto não letal, com seu próprio número de dano e sua própria rolagem de status.

:::diagram extra-hit-ladder

Todos os Golpes Extras de habilidade obedecem a **5 leis compartilhadas**:
1. **Disparo por instância**: Cada projétil de Tiro Múltiplo, acerto direto, explosão, tique de feixe, salto de cadeia, contato de Penetração, ricochete, golpe corpo a corpo e onda de impacto no chão dispara seu próprio Golpe Extra.
2. **Trava de alvo abatido**: Se o acerto gatilho matar o alvo, o Golpe Extra não dispara.
3. **Crítico herdado, nunca rerrolado**: Golpes Extras de habilidade multiplicam o acerto gatilho finalizado (herdando crítico, ponto fraco e `F¹`) sem rerrolar crítico nem elevar **Devouring Attrition** ao quadrado (`21×` nunca vira `441×`).
4. **Sem encadeamento cruzado**: **Laceração Tóxica**, **Sussurro de Xata** e **Munição Elemental** nunca disparam uns aos outros; quando acumulados, executam estritamente em paralelo a partir do acerto primário da arma.
5. **Mitigação real do alvo**: Cada Golpe Extra passa por escudos, Guarda Reforçada (`×1.5` Void), armadura e resistências de vida (Tóxico atravessa escudos).

### A Escada de Tripla Aplicação de Facção {#faction-ladder}

| Etapa de Dano | Expoente | Primed Bane (`+55%`, `F = 1.55`) | Rugido Fortificante (`+100%`) + Primed Bane (`F = 2.55`) |
| --- | :---: | :---: | :---: |
| Acerto Direto da Arma | `F¹` | `1.55×` | `2.55×` |
| DoT Comum da Arma / Detonação Explosiva | `F²` | `2.40×` | `6.50×` |
| **Golpe Extra Direto** (e acerto propagado de **Influência (Armas Brancas)**) | **`F²`** | **`2.40×`** | **`6.50×`** |
| **DoT de Golpe Extra** (e **Sussurro de Xata via Explosivo** / **DoT de Influência**) | **`F³`** | **`3.72×`** | **`16.58×`** |

### Substituição da Base de Status vs. Retorno em Dano 0 {#status-base}

```text
Dano do Golpe Extra   = Acerto Gatilho × Fatia × Correção de Parêntese × F       (contém todos os elementos + F²)
Tique de DoT do Extra = 0.5 × Dano do Golpe Extra × (1 + ElemCorresp%) × S × F   (atinge F³)
```

* **Todo mod elemental alimenta a base do DoT**: Mods Glaciais ou Radioativos nunca escalam um proc Tóxico comum, mas sob **Laceração Tóxica**, **Caminho da Seda** ou **Municiamento** Tóxico eles aumentam o acerto gatilho → aumentam o Golpe Extra → aumentam a base do DoT Tóxico.
* **Elementos correspondentes aplicam duas vezes**: `+90% Tóxico` escala o Golpe Extra via parêntese elemental e depois multiplica o DoT Tóxico forçado novamente por `(1 + 0.90)`.
* **Exceção de dano 0 (**Debilitação (Armas Primárias)**)**: Uma divisão de `0%` de dano não substitui nada, portanto seu proc forçado volta à **`Base Modificada` do acerto gatilho** (mods elementais excluídos), ainda aplicando **`F³`**.

### Crédito de Abate e a Divisão de Abates em Ponto Fraco {#weakpoint-kill-split}

Abates finais pertencem à arma gatilho, **mas condições de abate em ponto fraco se dividem em duas**:

| Tipo de Condição ao Abater | Exemplos | Abate na Cabeça de Sussurro de Xata / Munição Elemental? | Abate de Laceração Tóxica? |
| --- | --- | :---: | :---: |
| **Abate Padrão de Arma** | **Impiedade (Armas Primárias)**, **Galvanized Chamber** | **Sim** | **Sim** |
| **Abate com Proxy de Acerto em Ponto Fraco** | **Precisão Letal (Armas Primárias / Secundárias)**, **Galvanized Scope / Crosshairs**, **Recuo Estratégico** do Cyte-09 | **Não** (sem proxy de ponto fraco) | **Não** (torso forçado) |
| **Abate Simples em Parte da Cabeça** | **Pax Bolt**, **Perigale**, **Tenacious Bond**, evoluções da Zariman | **Sim** (copia a parte da cabeça) | **Não** (torso forçado) |

> [!BUILD]
> Se sua build depende de **Precisão Letal**, **Galvanized Scope** ou extensões de duração de **Recuo Estratégico** do Cyte-09, cuidado com **Sussurro de Xata** ou **Municiamento** roubando o crédito de abate em ponto fraco sempre que o Golpe Extra der o último fiapo de dano.

### Todos os 11 Membros de Golpe Extra em Resumo {#members}

| Família | Membro | Fatia Base (`100%` Força) | Elemento | Status | Ponto Fraco | Parêntese / Snapshot | Explosivo? | Restrições Principais |
| --- | --- | :---: | :---: | :---: | :---: | --- | :---: | --- |
| **Reconstrução de Comportamento** | **Laceração Tóxica** (Saryn 3) | `30%` arma/glaive · `60%` corpo a corpo | Tóxico | **Forçado** | `1×` | **IPS oculto** da arma | Não | Corpo a corpo `2×`, glaives arremessadas `1×`; reset em disparo alt. atrasado |
| **Pacote de Arma** | **Sussurro de Xata** (Xaku 1) | `26%` | Void | `1` rolagem (máx. 1) | **`2×`** | **Direto** do projétil | **Sim (`F³`)** | Dispara em vizinhos Explosivos em 5 m; bloqueia Attrition `441×` |
| **Munição Elemental** | **Caminho da Seda** (Oraxia 4) | `40%` / `80%` parede | Tóxico | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Max**; Primária/Secundária + baterias; sem Encarnado |
| **Munição Elemental** | **Municiamento** (Cyte-09 2) | `25%` / `50%` Sniper | Escolhido (10) | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Med**; limpa ao recarregar; sem baterias/Tomos/Encarnado |
| **Munição Elemental** | **Runa Daemonium** (Uriel) | `30%` (+`30%` FR) | Ígneo | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Med**; `10 s × Dur`; **FR persiste em Encarnado e sob Oraxia** |
| **Munição Elemental** | **Sangodae** (Narin) | `50%` (fixo) | Glacial | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Med**; fixo `15 s`; baterias OK; sem Encarnado |
| **Munição Elemental** | **Gastroparesia** (Grendel) | `15%–75%` (`5×15%`) | Gasoso | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Med**; escala com contagem no estômago (máx. 5); sem Encarnado |
| **Munição Elemental** | Recarga da **Reconifex** | `25%` (fixo) | Ígneo | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Low** (nunca sobrescreve outros bônus); limpa ao recarregar |
| **Divisão Dano 0** | **Debilitação (Armas Primárias)** | `0%` | Elem. dividido | **Forçado** | `1×` | `Base Modificada` gatilho (`F³`) | Não | Arcano Primário; dispara com 10 acúmulos de status combinado |
| **Corpo a Corpo #1** | **Duplicação (Armas Brancas)** | `100%` (crítico Tier-1) | Mesmo | Nova rolagem | Herdado | Pré-CO (`0%` CO, `F¹`/`F²`) | Não | Pesados/glaives/ondas OK; bloqueia Laceração/Xata/Influência |
| **Corpo a Corpo #2** | **Influência (Armas Brancas)** | Fatia elem. | Proc propagado | **Forçado** | `1×` (HS `V₁`) | Pós-CO (`F₁·F₂` / `F₁·F₂²`) | Não | Propagação `20 m`; procs forçados de fatia `0%` ainda dão DoT completo |

---

## 2. Laceração Tóxica e Painéis Físicos Ocultos {#hidden-ips}

:::widget extra-hit

### Regras Centrais, Corpo a Corpo 2× vs. Glaives Arremessadas 1× {#toxic-lash-rules}

**Laceração Tóxica** (Saryn 3, `20 / 24 / 26 / 30% × Força`, 100% Tóxico forçado, estoura **Esporos Venenosos**, gera **Nuvem Contagiosa**):
1. **Corpo a Corpo `2×` vs. Glaive Arremessada `1×`**: Golpes diretos, varreduras e impactos no chão recebem **`2×` (`60% × Força`)**; **voos de glaive arremessada e detonações pesadas no ar** resolvem como acertos à distância (**`1×` / `30% × Força`**).
2. **Torso `1×` forçado e sem disparo por procs**: Rejeita todo dano originado de procs (**detonações Explosivas, arcos Elétricos e nuvens Gasosas nunca acionam Laceração Tóxica**).
3. **Lê sempre o comportamento de impacto ativo da arma**: Nunca consulta entidades de projétil → cria o desalinhamento de IPS oculto em 271 modos.
4. **Bônus pós-coalescência aplicam duas vezes**: Bônus incondicionais pós-coalescência (como **Formação de Valência** do Lavos) amplificam tanto o acerto primário quanto o parêntese reconstruído da **Laceração Tóxica**.
5. **Trava de canal único em `+1,596.875%`**: Compartilhada com **Sussurro de Xata** — se qualquer canal modificado isolado exceder `15.96875×` (`511/32`), a normalização reescala todos os canais proporcionalmente para baixo.

:::example Prova Resolvida: Por Que 30% de Laceração Tóxica Supera um Proc Tóxico Comum da Arma (+30.2% a 100% Força)
Arma hitscan: `100` Base, `+165%` Base (`2.65×`), `+90%` Glacial + `+90%` Tóxico (`2.80×`), `+55%` Facção (`F = 1.55`), `100%` Força (`30%` Laceração), acerto no corpo sem armadura:

| Componente | Cálculo | Acerto / Tique | Total em 6 Tiques | Facção |
| --- | --- | :---: | :---: | :---: |
| Base Modificada | `100 × 2.65` | `265.0` | — | — |
| Acerto Direto da Arma | `265 × 2.80 × 1.55` | **`1,150.1`** | — | `F¹` |
| DoT Tóxico Comum da Arma | `0.5 × 265 × 1.90 × 1.55²` | `604.8` | `3,629.0` | `F²` |
| Golpe Extra da Laceração Tóxica | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | `F²` |
| **DoT Tóxico Forçado da Laceração Tóxica** | `0.5 × 534.8 × 1.90 × 1.55` | **`787.5`** | **`4,724.9`** | **`F³`** |

Com `200%` de Força (`60%`), cada tique alcança `1,575.0` — **`2.6×`** um proc Tóxico comum.
:::

### Por Que Cartões de Projétil e Laceração Tóxica Discordam {#why-mismatch-happens}

* **Armas hitscan e de feixe** causam dano diretamente a partir do painel de comportamento de impacto no nível da arma (cartão e comportamento são 100% idênticos).
* **Armas de projétil** (arcos, lançadores, virotes, armas de plasma, secundárias arremessáveis, glaives arremessadas) armazenam seu cartão, acerto direto e explosão em uma **entidade de projétil** separada. O comportamento de impacto não utilizado no nível da arma mantém um **modelo padrão de terços iguais (`33.3/33.3/33.3`)** ou uma **divisão herdada do molde-pai**.

```text
Parêntese do Cartão     = 1 + ΣElem% + (w_card_I × m_I + w_card_P × m_P + w_card_S × m_S)
Parêntese da Laceração  = 1 + ΣElem% + (w_hidden_I × m_I + w_hidden_P × m_P + w_hidden_S × m_S)
```

Mods elementais (`ΣElem%`) funcionam normalmente; **mods físicos e atributos IPS de Riven (`m_k`) escalam estritamente por `w_hidden`**.

:::example Prova Resolvida: Akarius Prime (+120% Perfurante Adiciona 0% ao Foguete, +34.3% à Laceração Tóxica)
O cartão da **Akarius Prime** é **`100% Colisivo`**, mas o comportamento de impacto oculto é **`10% I / 80% P / 10% S`**. Com `100` base, `+180%` elementos (parêntese `2.80`), `F = 1.0`:

| Mod Adicionado | Parêntese Cartão | Acerto Foguete | Parêntese Oculto | Laceração Tóxica (30%) | vs. Base | Municiamento (25%) | vs. Base |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Base (`+180%` Elem) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% Colisivo** (**Pummel**) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% Perfurante** (**Bore**) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% Cortante** (**Maim**) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |
:::

### Seis Padrões de Painel Oculto (271 Modos Desalinhados) {#six-hidden-patterns}

| Padrão Oculto | Modos | Fatia Oculta (I/P/S) | Armas Representativas |
| --- | :---: | :---: | --- |
| **Terços Iguais Padrão** | `182` | `33.3 / 33.3 / 33.3` | **Acceltra Prime**, **Bramma Kuva**, **Zarr Kuva**, **Boltor Prime**, **Laetum** (Encarnado), **Phenmor** (Base), **Ayanga Kuva**, **Larkspur Prime** (Carregado), **Catchmoon**, todas as 13 corpo a corpo arremessáveis / glaives |
| **Herdado Personalizado** | `49` | Específico da arma | **Akarius Prime** (`10/80/10`), **Laetum** Base (`10/80/10`), **Felarx** Base (`28/42/30`), **Alternox Prime** (`75/15/10`), **Chakkhurr Kuva** (`37/29/34`), **Tombfinger** (`0/50/50`), **Zymos** (`43/10/47`), **Velocitus** (`40/35/25`) |
| **Colisivo Puro** | `27` | `100 / 0 / 0` | **Ogris Kuva**, **Epitaph Prime**, **Lanka**, **Latron Prime** (AoE Encarnado), **Phenmor** (Encarnado), **Angstrum Prisma** (Encarnado), **Miter** (Base), **Bassocisto Coda**, **Nagantaka Prime** (Alt) |
| **Elemental Puro (`0%` IPS)** | `10` | `0 / 0 / 0` | **Astilla Prime**, **Felarx** (Encarnado), **Cedo Prime** (Alt), **Battacor**, **Corinth** (Alt), **Afentis** (Base) — mods físicos adicionam `0%` |
| **Cortante Puro** | `2` | `0 / 0 / 100` | **Komorex**, **Mandonel** (Base) — mods Cortantes aplicam-se a `100%` |
| **Perfurante Puro** | `1` | `0 / 100 / 0` | **Harpak** (Arpão de Disparo Alt.) |

### Trocas de Modo e Resets em Disparo Alternativo Atrasado {#mode-flips}

* **Trocas em Encarnado e Disparo Alt.**: **Felarx** (`28/42/30` → `0/0/0` Encarnado) · **Laetum** (`10/80/10` → `33/33/33`) · **Phenmor** e **Angstrum Prisma** (`33/33/33` → `100% I`) · **Miter** (`100% I` → `33/33/33`) · **Hystrix Prime** (espinhos Tóxicos `60/10/30` vs Glacial/Ígneo/Elétrico `33/33/33`) · **Alternox Prime** (`75/15/10` → `33/33/33` Alt) · **Aeolak** (`33/33/33` → `37/29/34` Alt).
* **Corpo a Corpo Arremessáveis (**Glaive Prime**, **Xoris**, **Marreta do Lobo**)**: Golpes usam o IPS do cartão + `2×` Laceração; arremessos/detonações viram `33/33/33` + `1×` Laceração.
* **Disparos Alternativos Atrasados (**Plinx Tenet**, **Bubônico / Bubônico Coda**)**: O comportamento ativo reverte para o Primário antes da granada/vórtice explodir, portanto **Laceração Tóxica** avalia o painel do Disparo Primário.
* **Arch-Armas Atmosféricas**: A tabela de armas pesadas sobrescreve comportamentos base (ex.: **Ayanga Kuva** muda de `80% Cortante` para `33/33/33`).

---

## 3. Sussurro de Xata: Pacote Vinculado à Arma e Explosivo F³ {#xatas-whisper}

### Duplicação de Ponto Fraco, Limite de 1 Void e Proteção de Devouring Attrition {#xata-core}

**Sussurro de Xata** (Xaku 1, `20 / 22 / 24 / 26% × Força` Void, reduzido pela metade no espaço Archwing) constrói um pacote completo atribuído à arma:
1. **Único Golpe Extra que aplica pontos fracos e Acertos na Cabeça duas vezes**: Em um acerto de `1,000` base acertando cabeça `3×` com `F = 1.55` (acerto de `4,650`), **Laceração Tóxica** (`30%`, corpo `1×`) causa `2,162.3`, enquanto **Sussurro de Xata** (`26%`, segunda cabeça `3×`) causa **`5,621.9` (`2.60×` maior)**.
2. **Checagem única de status limitada a 1 acúmulo Void**: Mesmo com `400%` de Chance de Status, **Sussurro de Xata** aplica no máximo 1 proc Void por acerto.
3. **Proteção de Devouring Attrition**: Suprime o `21×` de não-crítico durante **Sussurro de Xata** para que ele nunca vire `441×`. Crítico plano (**Vingança Arcana**, Perfurante) pode fazer **Sussurro de Xata** dar crítico com CD base `1.0×` (ganhando dano apenas com CD plano como **Tenacious Bond** `+1.2×` ou **Glacial**).
4. **Ordem de espaços Helminth**: **Sussurro de Xata** e **Laceração Tóxica** se silenciam mutuamente enquanto resolvem na ordem dos espaços de habilidade (`Espaço 1/2` Xata antes do `Espaço 3` Laceração; `Espaço 4` Xata depois).

### Ramificação de Impacto Direto em Projéteis {#xata-projectile-branch}

* **Hitscan, feixes e corpo a corpo**: Lê o comportamento de impacto ativo da arma (igual à **Laceração Tóxica**).
* **Armas de projétil**: Lê **apenas o painel de impacto direto do projétil** — evitando o desalinhamento de IPS oculto da **Laceração Tóxica** em acertos diretos, **mas ainda usando o painel de impacto direto em explosões radiais**. Exemplo: o AoE Encarnado da **Latron Prime** é `70 Perfurante + 70 Ígneo`, enquanto seu impacto direto é `100% Colisivo` — logo, na explosão AoE, `+120% Colisivo` escala **Sussurro de Xata** para `2.2×` enquanto `+120% Perfurante` adiciona `0%`. Qualquer dano extra plano da arma divide-se igualmente entre os canais base positivos.

### Sinergia com Detonação Explosiva (Vizinhos em 5 m a F³) {#blast-triple-dip}

Detonações **Explosivas** já carregam **`F²`** sem mods elementais (`parêntese = 1`). Como **Laceração Tóxica** e **Munição Elemental** rejeitam dano vindo de procs, **Sussurro de Xata é o único Golpe Extra acionado por detonações Explosivas** — adicionando **`F³`** e **restaurando todo o parêntese elemental/físico da arma**:
* **Expiração de acúmulo único em `1.5 s`**: Dispara 1 acerto de **Sussurro de Xata** por acúmulo expirado no hospedeiro sobrevivente (`0.30 × Base Modificada × F²`).
* **AoE Explosivo de `5 m` com 10 acúmulos ou ao morrer**: Todo vizinho sobrevivente em `5 m` recebe o acerto Explosivo agregado (`3.0 × Σbases × F²`) e dispara **1 acerto de Sussurro de Xata em `F³` + parêntese completo da arma**.

:::example Prova Resolvida: 26% de Sussurro de Xata via Explosivo de 10 Acúmulos Supera a Própria Explosão (+13%)
`265` Base Modificada (`100` + `+165%`), `+180%` elementos (`2.80×`), `+55%` Facção (`F = 1.55`), `100%` Força (`26%` Xata):
```text
AoE Explosivo 10 acúm. no vizinho a 5 m (F², sem elem)       = 3.0 × 265 × 1.55²            = 1,910.0
Sussurro de Xata nesse vizinho (F³ + parêntese 2.80×)        = 1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2
```
Esse único acerto Void de `26%` (`2,155.2`) bate o Explosivo de 10 acúmulos (`1,910.0`) em **13%**, é **`4.65×`** maior que **Sussurro de Xata** em um tiro direto no corpo (`463.5`), e gera uma bolha Void que puxa os tiros seguintes de volta para o grupo.
:::

---

## 4. A Família Munição Elemental (Todas as 6 Fontes) {#elemental-ammo}

**Caminho da Seda** (Oraxia 4), **Municiamento** (Cyte-09 2), **Runa Daemonium** (passiva do Uriel), **Sangodae** (passiva da Narin), **Gastroparesia** (ampliação do Grendel) e Recarga Ativa da **Reconifex** passam todas por **um único manipulador compartilhado de Munição Elemental** e disputam **um espaço por arma de fogo** (junto com Decretos de Duviri e a bênção de `50%` Glacial de Yuvan Peak).

### Fluxo Compartilhado de Cópia Direta e Quantização 1/32 {#elemental-ammo-shared}

1. **Copia o acerto aplicado diretamente (zero desalinhamento de IPS oculto)**: Soma as frações de dano quantizadas em `1/32` (passos de `0.03125`) nos canais físico/elemental/Void/Tau (excluindo Finalizador/Cinemático). Em uma arma de terços iguais (`33.3% × 3`), cada canal quantiza para `11/32`, somando `33/32 = 1.03125` — um ganho gratuito de **`+3.125%`**.
2. **100% status forçado e escada `F² / F³`**: Puxa todos os mods elementais da arma para a base do DoT (no Gasoso de **Gastroparesia**, todos os elementos da arma entram na base do Golpe Extra de `75%`, enquanto o tique Gasoso externo lê apenas bônus literais de Gasoso como **Leaded Gas**).
3. **Ponto fraco travado em `1×` e críticos bloqueados**: Mesmo bônus planos de Chance Crítica de Warframes não fazem **Munição Elemental** dar crítico.
4. **Apenas armas de fogo Primárias/Secundárias em forma base**: Suprimida em **Formas Encarnadas** (a Forma Base continua elegível); bloqueia corpo a corpo, Arch-Armas, detonações Explosivas e Golpes Extras de script (**Laceração Tóxica** e **Sussurro de Xata** rodam em paralelo com o bônus vencedor de Munição Elemental).
5. **Sem proxy de acerto em ponto fraco**: Abates finais não acumulam **Precisão Letal**, **Galvanized Scope/Crosshairs** nem **Recuo Estratégico** do Cyte-09.

### Matriz Completa dos 6 Membros e Pilha de Prioridade (`Max > Medium > Low`) {#elemental-ammo-matrix}

Apenas **um** bônus de Munição Elemental fica ativo por arma de fogo, escolhido por nível (`Max > Medium > Low`, e depois pela maior fatia resolvida dentro de `Medium`; bônus de menor prioridade voltam automaticamente quando o de maior prioridade expira):

| Propriedade | **Caminho da Seda** (Oraxia 4) | **Municiamento** (Cyte-09 2) | **Runa Daemonium** (Uriel) | **Sangodae** (Narin) | **Gastroparesia** (Grendel) | Recarga **Reconifex** |
| --- | --- | --- | --- | --- | --- | --- |
| **Elemento** | **Tóxico** | Selecionável (**10**) | **Ígneo** (+ Cadência de Tiro) | **Glacial** | **Gasoso** | **Ígneo** |
| **Fatia Base** | `40%` (`80%` na parede) | `25%` (`50%` Snipers / **Neutralizador**) | `30%` (+`30%` FR) | Fixo `50%` | `15%`/inimigo (`75%` com 5) | Fixo `25%` |
| **Escala com Força** | **Sim** | **Sim** (fixado na conjuração) | **Sim** (`100%` se subsumido) | **Não** (`15 s` fixo) | **Não** (nível × estômago) | **Não** |
| **Compartilhável** | Próprio | **Esquadrão** (2 caixas) | **Esquadrão** (`10 s × Dur`) | Próprio / runa do cliente | Próprio | Próprio |
| **Baterias e Tomos** | **Sim** | **Excluídos** (**Nataruk**, **Fulmin**, **Shedu**, **Bubônico**, **Cycron**, **Plinx**, **Basmu**, **Rifle de Fluxo**, **Pax Charge**, **Grimório**) | **Sim** | **Sim** | **Sim** | N/A |
| **Formas Encarnadas** | **Excluídas** | **Excluídas** | **Excluídas** (**FR segue ativa**) | **Excluídas** | **Excluídas** | N/A |
| **Limpa ao Recarregar** | Não | **Sim** | Não | Não | Não (com estômago > 0) | **Sim** |
| **Prioridade do Espaço** | **Max (`1º`)** | Medium (`2º`) | Medium (`2º`) | Medium (`2º`) | Medium (`2º`) | **Low (`3º`)** |

* **Bônus dividido do Uriel**: A Cadência de Tiro `+30% × Força` da **Runa Daemonium** é um bônus padrão separado de Cadência de Tiro (aditivo com mods de FR) — ela continua ativa mesmo em **Formas Encarnadas** e mesmo quando **Caminho da Seda** sobrescreve o espaço de Munição Elemental.
* **Municiamento e arcos sem bateria**: Arcos sem bateria (**Pavor**, **Cinta**, **Paris Prime**) e **Epitaph Prime** usam reserva de munição e **recebem** Municiamento; **Nataruk** (marcada como bateria) e Kitguns com **Pax Charge** não recebem.

### Acid Shells e Cadeias de Explosão de Cadáveres (`F¹ → F² → F³`) {#acid-shells-extra-hit}

Na **Sobek / Sobek Kuva**, **Acid Shells** detona alvos abatidos causando `450 Corrosivo + 45% da Vida Máxima Base do Inimigo como Explosivo` em um raio de `10 m` (queda linear, `0%` crítico, `0%` status). Como a explosão é atribuída à arma:
1. **A explosão escala `F¹`, Golpes Extras `F²`, DoTs de Golpes Extras `F³`**: Vizinhos sobreviventes acionam **Sussurro de Xata**, **Laceração Tóxica** e a **Munição Elemental** ativa diretamente sobre a explosão de `45% da Vida Máx.`.
2. **Abates diretos de Golpe Extra encadeiam; abates por status não (Atualização 44.1.3)**: Abates diretos da explosão ou de Golpes Extras detonam imediatamente o **Acid Shells** do vizinho; mortes causadas depois por status/DoT vindo de um Golpe Extra do **Acid Shells** não reacendem **Acid Shells**.

---

## 5. Divisão de Status com Dano 0: Debilitação (Armas Primárias) vs. Sobrecarga (Armas Secundárias) {#primary-debilitate}

Contra alvos com **10 acúmulos** de um status combinado, **Debilitação (Armas Primárias)** gera um **Golpe Extra de `0%` de dano** forçando 1 elemento base constituinte aleatório (`50/50`, sem consumir os acúmulos combinados):

| Combinado em 10 Acúmulos | Divisão Base `50/50` |
| --- | :---: |
| **Explosivo** / **Radioativo** / **Gasoso** | Ígneo ou Glacial · Ígneo ou Elétrico · Ígneo ou Tóxico |
| **Magnético** / **Viral** / **Corrosivo** | Glacial ou Elétrico · Glacial ou Tóxico · Elétrico ou Tóxico |

* **Retorno à base em dano 0 + `F³`**: Lê a `Base Modificada` do acerto gatilho (sem mods elementais) enquanto ainda aplica **`F³`**.
* **Descarta a parte atingida**: Constrói um pacote novo sem copiar cabeça/ponto fraco (**Sobrecarga (Armas Secundárias)** altera o pacote existente e mantém sua parte atingida).
* **Deduplicado por callback**: Vários elementos combinados válidos sorteando o mesmo elemento base em um único acerto aplicam no máximo 1 acúmulo daquele elemento (elementos diferentes sorteados aplicam juntos).

---

## 6. Arcanos de Golpe Extra Corpo a Corpo: Divisão de Dois Snapshots {#melee-arcanes}

**Duplicação (Armas Brancas)** e **Influência (Armas Brancas)** comportam-se como opostos espelhados porque capturam **dois snapshots diferentes** do golpe:

:::diagram melee-snapshots

### Duplicação (Armas Brancas): Repetição em Crítico Amarelo Tier-1 e 0% CO {#melee-duplicate}
No Nível 5 (`100%` de chance), repete o golpe em **acertos críticos amarelos exatos de Tier 1**:
1. **Trava estrita de Tier 1 após todos os bônus críticos**: Rejeita não-críticos e críticos laranja/vermelhos (`Tier ≥ 2`). **Blood Rush**, **Progressão Colérica**, **Vingança Arcana**, **Perfurante** (`+5%–+25%`) e upgrades de tier **Vigilante** resolvem *antes* da trava (logo, um upgrade amarelo→laranja do Vigilante desqualifica a duplicação).
2. **Ampla elegibilidade**: Cobre ataques leves, ataques pesados, **ricochetes e detonações pesadas de glaives arremessadas**, disparos de lâmina-arma, adagas da **Quassus** e ondas de energia corpo a corpo (**Lâmina Exaltada**, **Vendaval Desértico**, **Syam**, **Corufell**, **Ódio** Encarnado). Ondas radiais de impacto no chão (`0%` crítico base) exigem bônus planos de crítico.
3. **`0%` Condition Overload no Acerto 2**: Repete o snapshot Pré-Passo 1 como um acerto tipado como DoT — pulando **Condition Overload** enquanto mantém **Pressure Point**, multiplicadores de postura/pesado, continuidade e pontos fracos.
4. **Facção uma vez (`F¹`/`F²`) e zero gatilhos cruzados**: Nova rolagem de crítico e status, `+0` combo, dispara **Shattering Impact** novamente e **nunca dispara Laceração Tóxica, Sussurro de Xata, Influência (Armas Brancas) ou a si mesmo**.

### Influência (Armas Brancas): Snapshot Pós-CO, Procs de Fatia 0% e Propagação F³ {#melee-influence}
`20%` de chance em um proc Elétrico corpo a corpo para abrir uma janela de propagação de **`18 s` e `20 m`** (ignora linha de visão; não pode ser renovada enquanto ativa):
1. **Propaga todos os 10 status elementais** (incluindo procs elementais forçados de postura/ataque pesado). Exclui IPS físico, Void, Suspenso e todos os procs de Golpes Extras de script (**Laceração Tóxica**, **Sussurro de Xata** e **Munição Elemental** nunca abrem nem se propagam pela Influência).
2. **Fixa uma vez os multiplicadores da vítima primária `V₁` (`B₁`)**: O **Condition Overload**, acerto na cabeça corpo a corpo (`3×`), crítico e `F₁` de `V₁` ficam gravados em `B₁`. Vizinhos `V₂` recebem um acerto de torso `1×` sem reavaliar CO e sem rerrolar crítico.
3. **Procs forçados de fatia `0%` ainda propagam DoTs de base completa**:
   ```text
   Direto Propagado = (B₁ × F₂) × fatia elemental         (F₁·F₂ = F² mesma facção; 0 se fatia for 0%)
   DoT Propagado    = fixa (B₁ × F₂) inteiro, tique × F₂  (ignora fatia; F₁·F₂² = F³ mesma facção)
   ```

> [!BUILD]
> Combine **Duplicação (Armas Brancas)** com builds de **Pressure Point** / dano base ajustadas perto de `100%` de Chance Crítica (evitando ultrapassar para críticos laranja e conjuntos Vigilante); combine **Influência (Armas Brancas)** com **Condition Overload** + **Facção** (`F³`) + posturas com procs elementais forçados, pois mesmo procs forçados de fatia `0%` propagam DoTs com força total em `20 m`.

---

## 7. Mitos Comuns vs. Realidade {#misconceptions}

> [!MYTH]
> **Myth**: Sussurro de Xata e Laceração Tóxica compartilham o mesmo desalinhamento de painel físico oculto em armas de projétil.
> **Reality**: Apenas **Laceração Tóxica** lê o comportamento de impacto oculto da arma (`271` modos). **Sussurro de Xata** lê o **painel de impacto direto do projétil** (batendo com acertos diretos, mas também lendo o IPS do impacto direto em explosões radiais como a **Latron Prime** Encarnado). **Munição Elemental** copia o acerto aplicado diretamente sem nenhum desalinhamento.

> [!MYTH]
> **Myth**: Glaives arremessadas recebem o multiplicador corpo a corpo de `2×` da Laceração Tóxica.
> **Reality**: Golpes diretos, varreduras e impactos no chão recebem `2×` (`60% × Força`); **voos de glaives arremessadas e detonações pesadas no ar** resolvem como acertos à distância (`1×`, `30% × Força`) usando o painel de arremesso `33.3/33.3/33.3`.

> [!MYTH]
> **Myth**: Abates na cabeça finalizados por Sussurro de Xata ou Municiamento acumulam Precisão Letal, Galvanized Scope ou Recuo Estratégico do Cyte-09.
> **Reality**: Ambos constroem pacotes de script sem proxy de acerto em ponto fraco. Abates padrão (**Impiedade**, **Galvanized Chamber**) e checagens simples de parte da cabeça (**Pax Bolt**, **Perigale**) creditam normalmente, enquanto abates em ponto fraco com proxy de acerto (**Precisão Letal**, **Galvanized Scope/Crosshairs**, **Recuo Estratégico**) não creditam.

> [!MYTH]
> **Myth**: Sussurro de Xata acima de 100% de status aplica múltiplos procs Void ou eleva Devouring Attrition ao quadrado para `441×`.
> **Reality**: **Sussurro de Xata** executa uma única checagem de status limitada a **1 proc Void por acerto**, e suprime **Devouring Attrition** durante sua execução para que `21×` seja herdado uma vez e nunca elevado ao quadrado.

> [!MYTH]
> **Myth**: Duplicação (Armas Brancas) funciona apenas em ataques leves e copia Condition Overload para o Acerto 2.
> **Reality**: **Duplicação (Armas Brancas)** dispara em qualquer **crítico amarelo exato de Tier 1** (incluindo pesados, glaives arremessadas, lâminas-arma, **Quassus** e ondas de energia), repete o snapshot Pré-CO (**`0%` Condition Overload**, acerto `F¹`) e não pode disparar **Laceração Tóxica**, **Sussurro de Xata** ou **Influência (Armas Brancas)**.

> [!MYTH]
> **Myth**: Um proc elemental forçado com fatia `0%` causa zero DoT quando propagado por Influência (Armas Brancas).
> **Reality**: Ele causa `0` de dano direto propagado nos vizinhos em `20 m`, mas o proc propagado fixa a base **completa** do acerto no alvo primário (CO de `V₁`, ponto fraco, crítico e **`F³`** em grupos da mesma facção).

> [!MYTH]
> **Myth**: A escala de parêntese elemental em Laceração Tóxica e Sussurro de Xata não tem limite.
> **Reality**: Se qualquer canal de dano modificado isolado exceder `15.96875×` (`511/32`) durante a reconstrução do parêntese, a normalização trava esse canal e reduz proporcionalmente todos os outros canais.

---

## 8. Resumo de Referência Rápida {#summary}

| Pergunta | Resposta |
| --- | --- |
| Quantas vezes o Dano de Facção é aplicado? | Acerto da arma `F¹` → Golpe Extra `F²` → DoT do Golpe Extra **`F³`** (**Sussurro de Xata via Explosivo** bate `F³` direto). |
| Por que DoTs de Golpes Extras superam DoTs da arma? | Golpes Extras com dano substituem `Base Modificada` pelo próprio Golpe Extra, trazendo todos os mods elementais para a base do DoT mais `F³`. |
| Por que abates na cabeça de Sussurro de Xata / Municiamento pulam Precisão Letal? | Golpes Extras de script não carregam proxy de acerto em ponto fraco, então checagens com proxy (**Precisão Letal**, **Galv. Scope**, **Recuo Estratégico**) não os creditam. |
| Como Laceração Tóxica, Sussurro de Xata e Munição Elemental diferem em projéteis? | **Laceração Tóxica** lê o IPS oculto da arma (`271` modos; glaives arremessadas `1×`); **Sussurro de Xata** lê o painel direto do projétil (mesmo em AoE); **Munição Elemental** copia o acerto quantizado diretamente. |
| Múltiplos bônus de Munição Elemental acumulam ou funcionam em Forma Encarnada? | **Não** — todos os 6 dividem **1 espaço** (`Caminho da Seda` > `Municiamento`/`Daemonium`/`Sangodae`/`Gastroparesia` > `Reconifex`) e param em Formas Encarnadas (a **Cadência de Tiro da Runa Daemonium** continua ativa em ambos). |
| Como Acid Shells interage com Golpes Extras na Sobek? | A explosão escala `F¹` e dispara Golpes Extras em `F²` (DoT `F³`) nos vizinhos; abates diretos de Golpes Extras encadeiam Acid Shells, abates por status não (Atualização 44.1.3). |
| Qual Golpe Extra dispara a partir de detonações Explosivas? | **Apenas Sussurro de Xata** — disparando tanto nas expirações de `1.5 s` quanto em cada vizinho sobrevivente em `5 m` com `F³` + parêntese restaurado da arma. |
| Por que Duplicação (Armas Brancas) e Influência (Armas Brancas) agem tão diferente? | **Duplicação** repete Pré-CO (`0%` CO, `F¹`, só amarelo Tier-1, sem gatilhos cruzados); **Influência** propaga Pós-CO em `20 m` (`F²` direto, DoT `F³` de base completa mesmo em procs forçados de fatia `0%`). |
