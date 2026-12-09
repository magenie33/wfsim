> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/pt/mechanics/extra-hits | Simulator: https://wfsim.app/pt/mechanics/extra-hits#extra-hit-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/extra-hits | Reuse: https://wfsim.app/pt/reuse

# Golpes Extras e IPS Oculto

- **O Que Faz**: Gera uma **instância secundária separada de dano** ao lado de cada acerto não letal, com seu próprio número e rolagem de status
- **Escada de Facção**: Acerto da Arma **`F¹`** → Golpe Extra **`F²`** → DoT do Golpe Extra **`F³`** (**Sussurro de Xata via Explosivo** atinge **`F³`** direto)
- **Regra da Base do DoT**: Golpes Extras com dano substituem `Base Modificada` (**todos os elementos entram na base do DoT**); dano `0` (**Debilitação**) volta à base do gatilho
- **Fontes de Parêntese**: **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** → **IPS oculto** da arma (`271` modos) · **Sussurro de Xata** → direto do projétil · **Munição Elemental** → cópia exata do acerto
- **Espaço de Munição Elemental**: Todas as **6** fontes disputam **1 espaço/arma** (`Max > Medium > Low`); suprimidas em **Formas Encarnadas**
- **Armadilha de Crédito de Abate**: Golpes Extras de script não carregam **proxy de acerto em ponto fraco** — golpes finais pulam **Precisão Letal**, **Galv. Scope** e **Recuo Estratégico**


> [!TLDR] Resumo Rápido — 5 Regras que Mudam Como Você Monta Golpes Extras
> * **Dano de Facção aplica três vezes (`F³`)**: Como o Golpe Extra multiplica um acerto finalizado `F¹` por `F` novamente (`F²`) e substitui a `Base Modificada` para seu DoT forçado (`F³`), **Rugido Fortificante + Primed Bane (`F = 2.55`) escala DoTs de Golpes Extras em `16.58×`** — e todo mod elemental na sua arma (até Glacial ou Radioativo) passa a alimentar essa base de DoT.
> * **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica lê painéis físicos ocultos em armas de projétil**: Em **271 modos de arma**, o painel de comportamento no nível da arma discorda do cartão do projétil. Na **[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)** (cartão `100% Colisivo`, oculto `10/80/10`), equipar **`+120% Perfurante`** adiciona `0%` ao foguete, mas aumenta a **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** em **`+34.3%`**.
> * **Sussurro de Xata é o único Golpe Extra que duplica Acertos na Cabeça E dispara via Explosivo**: Ele lê painéis de impacto direto do projétil (evitando o IPS oculto da **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica**), dispara em toda detonação **Explosiva** de 5 m em **`F³`** com os elementos restaurados da arma e limita-se a 1 proc Void por acerto.
> * **Todos os 6 bônus de Munição Elemental disputam 1 espaço e param em Formas Encarnadas**: **Caminho da Seda** (`Max`) sobrescreve **Municiamento / Runa Daemonium / Sangodae / Gastroparesia** (`Medium`), que sobrescrevem **[Reconifex](https://wfsim.app/weapons/Reconifex)** (`Low`). Nenhum funciona em Formas Encarnadas — exceto a **Cadência de Tiro `+30% × Força` da Runa Daemonium**, que permanece ativa em ambos os casos.
> * **Duplicação (Armas Brancas) e Influência (Armas Brancas) leem snapshots opostos**: **Duplicação (Armas Brancas)** repete o snapshot Pré-CO (**`0%` Condition Overload**, apenas críticos amarelos exatos de Tier 1); **Influência (Armas Brancas)** propaga o acerto primário Pós-CO em `20 m` (**DoTs de base completa `F³`** mesmo em procs forçados de postura com `0%` de fatia).

## Fórmulas Principais

| Mecânica | Fórmula / Constante | Escopo e Exceções |
| --- | --- | --- |
| **Golpe Extra de Habilidade** | `GolpeExtra = AcertoGatilho × Fatia × CorrParêntese × SegundaParte × F` | `AcertoGatilho` carrega `F¹`, logo Golpe Extra é **`F²`**; só **Sussurro de Xata** mantém `SegundaParte`, os demais travam em `1×` |
| **Escada de Facção** | `Acerto da Arma F¹ → Golpe Extra F² → DoT do Golpe Extra F³` | `F = 1 + ModDeFacção + Rugido Fortificante`; **Sussurro de Xata via Explosivo** atinge **`F³`** no acerto Void direto |
| **Tique de DoT de Golpe Extra** | `TiqueDoT = 0.5 × GolpeExtra × (1 + ElemCorresp%) × S × F` | Golpes Extras com dano substituem `BaseModificada`; dano `0` (**Debilitação (Armas Primárias)**) volta à `BaseModificada` do gatilho (ainda `F³`) |
| **Fonte do Parêntese** | `Cartão = 1 + ΣE + Σ(w_card × m_k)` vs `Oculto = 1 + ΣE + Σ(w_hidden × m_k)` | **Munição Elemental** copia o acerto (`1`); **Sussurro de Xata** lê direto do projétil; **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** lê comportamento oculto (`271` modos) |
| **Duplicação (Armas Brancas)** | Crítico amarelo Tier-1 repete snapshot Pré-CO: **`0% CO`**, acerto `F¹` / DoT `F²` | Nova rolagem de crítico e status; não pode acionar [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica, Sussurro de Xata ou Influência (Armas Brancas) |
| **Influência (Armas Brancas)** | Propagação de `20 m` do acerto Pós-CO no hospedeiro: acerto `F₁·F₂` / DoT `F₁·F₂²` (**`F³`** mesma facção) | Propaga todos os 10 procs elementais; procs forçados de fatia `0%` causam `0` direto mas DoT de base completa |

---

## 1. Leis Unificadas de Todo Golpe Extra

Bônus elementais comuns (como **Eletrocussão Aliada**) somam-se ao conjunto de mods da arma. Um **Golpe Extra** gera uma **instância secundária separada de dano** ao lado de qualquer acerto não letal, com seu próprio número de dano e sua própria rolagem de status.

```text
Weapon Hit (F^1, Crit, Part)
  |-- Killing blow --> Stops (no Extra Hit)
  |-- Target survives --> Extra Hit (F^2, inherits Crit, no re-roll)
        * Toxic Lash     -> rebuilds bracket from weapon HIDDEN IPS (271 mismatched modes)
        * Xata's Whisper -> reads PROJECTILE direct panel + 2x weakpoint + triggers off Blast
        * Elemental Ammo -> copies landed quantized hit directly (1 shared slot: Max > Med > Low)
        --> Forced Status DoT uses Extra Hit as Modded Base (all elements enter base + F^3)
```

Todos os Golpes Extras de habilidade obedecem a **5 leis compartilhadas**:
1. **Disparo por instância**: Cada projétil de Tiro Múltiplo, acerto direto, explosão, tique de feixe, salto de cadeia, contato de Penetração, ricochete, golpe corpo a corpo e onda de impacto no chão dispara seu próprio Golpe Extra.
2. **Trava de alvo abatido**: Se o acerto gatilho matar o alvo, o Golpe Extra não dispara.
3. **Crítico herdado, nunca rerrolado**: Golpes Extras de habilidade multiplicam o acerto gatilho finalizado (herdando crítico, ponto fraco e `F¹`) sem rerrolar crítico nem elevar **Devouring Attrition** ao quadrado (`21×` nunca vira `441×`).
4. **Sem encadeamento cruzado**: **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica**, **Sussurro de Xata** e **Munição Elemental** nunca disparam uns aos outros; quando acumulados, executam estritamente em paralelo a partir do acerto primário da arma.
5. **Mitigação real do alvo**: Cada Golpe Extra passa por escudos, Guarda Reforçada (`×1.5` Void), armadura e resistências de vida (Tóxico atravessa escudos).

### A Escada de Tripla Aplicação de Facção

| Etapa de Dano | Expoente | Primed Bane (`+55%`, `F = 1.55`) | Rugido Fortificante (`+100%`) + Primed Bane (`F = 2.55`) |
| --- | :---: | :---: | :---: |
| Acerto Direto da Arma | `F¹` | `1.55×` | `2.55×` |
| DoT Comum da Arma / Detonação Explosiva | `F²` | `2.40×` | `6.50×` |
| **Golpe Extra Direto** (e acerto propagado de **Influência (Armas Brancas)**) | **`F²`** | **`2.40×`** | **`6.50×`** |
| **DoT de Golpe Extra** (e **Sussurro de Xata via Explosivo** / **DoT de Influência**) | **`F³`** | **`3.72×`** | **`16.58×`** |

### Substituição da Base de Status vs. Retorno em Dano 0

```text
Dano do Golpe Extra   = Acerto Gatilho × Fatia × Correção de Parêntese × F       (contém todos os elementos + F²)
Tique de DoT do Extra = 0.5 × Dano do Golpe Extra × (1 + ElemCorresp%) × S × F   (atinge F³)
```

* **Todo mod elemental alimenta a base do DoT**: Mods Glaciais ou Radioativos nunca escalam um proc Tóxico comum, mas sob **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica**, **Caminho da Seda** ou **Municiamento** Tóxico eles aumentam o acerto gatilho → aumentam o Golpe Extra → aumentam a base do DoT Tóxico.
* **Elementos correspondentes aplicam duas vezes**: `+90% Tóxico` escala o Golpe Extra via parêntese elemental e depois multiplica o DoT Tóxico forçado novamente por `(1 + 0.90)`.
* **Exceção de dano 0 (**Debilitação (Armas Primárias)**)**: Uma divisão de `0%` de dano não substitui nada, portanto seu proc forçado volta à **`Base Modificada` do acerto gatilho** (mods elementais excluídos), ainda aplicando **`F³`**.

### Crédito de Abate e a Divisão de Abates em Ponto Fraco

Abates finais pertencem à arma gatilho, **mas condições de abate em ponto fraco se dividem em duas**:

| Tipo de Condição ao Abater | Exemplos | Abate na Cabeça de Sussurro de Xata / Munição Elemental? | Abate de [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica? |
| --- | --- | :---: | :---: |
| **Abate Padrão de Arma** | **Impiedade (Armas Primárias)**, **Galvanized Chamber** | **Sim** | **Sim** |
| **Abate com Proxy de Acerto em Ponto Fraco** | **Precisão Letal (Armas Primárias / Secundárias)**, **Galvanized Scope / Crosshairs**, **Recuo Estratégico** do Cyte-09 | **Não** (sem proxy de ponto fraco) | **Não** (torso forçado) |
| **Abate Simples em Parte da Cabeça** | **Pax Bolt**, **[Perigale](https://wfsim.app/weapons/Perigale)**, **Tenacious Bond**, evoluções da Zariman | **Sim** (copia a parte da cabeça) | **Não** (torso forçado) |

> [!BUILD]
> Se sua build depende de **Precisão Letal**, **Galvanized Scope** ou extensões de duração de **Recuo Estratégico** do Cyte-09, cuidado com **Sussurro de Xata** ou **Municiamento** roubando o crédito de abate em ponto fraco sempre que o Golpe Extra der o último fiapo de dano.

### Todos os 11 Membros de Golpe Extra em Resumo

| Família | Membro | Fatia Base (`100%` Força) | Elemento | Status | Ponto Fraco | Parêntese / Snapshot | Explosivo? | Restrições Principais |
| --- | --- | :---: | :---: | :---: | :---: | --- | :---: | --- |
| **Reconstrução de Comportamento** | **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** (Saryn 3) | `30%` arma/glaive · `60%` corpo a corpo | Tóxico | **Forçado** | `1×` | **IPS oculto** da arma | Não | Corpo a corpo `2×`, glaives arremessadas `1×`; reset em disparo alt. atrasado |
| **Pacote de Arma** | **Sussurro de Xata** (Xaku 1) | `26%` | Void | `1` rolagem (máx. 1) | **`2×`** | **Direto** do projétil | **Sim (`F³`)** | Dispara em vizinhos Explosivos em 5 m; bloqueia Attrition `441×` |
| **Munição Elemental** | **Caminho da Seda** (Oraxia 4) | `40%` / `80%` parede | Tóxico | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Max**; Primária/Secundária + baterias; sem Encarnado |
| **Munição Elemental** | **Municiamento** (Cyte-09 2) | `25%` / `50%` Sniper | Escolhido (10) | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Med**; limpa ao recarregar; sem baterias/Tomos/Encarnado |
| **Munição Elemental** | **Runa Daemonium** (Uriel) | `30%` (+`30%` FR) | Ígneo | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Med**; `10 s × Dur`; **FR persiste em Encarnado e sob Oraxia** |
| **Munição Elemental** | **Sangodae** (Narin) | `50%` (fixo) | Glacial | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Med**; fixo `15 s`; baterias OK; sem Encarnado |
| **Munição Elemental** | **Gastroparesia** (Grendel) | `15%–75%` (`5×15%`) | Gasoso | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Med**; escala com contagem no estômago (máx. 5); sem Encarnado |
| **Munição Elemental** | Recarga da **[Reconifex](https://wfsim.app/weapons/Reconifex)** | `25%` (fixo) | Ígneo | **Forçado** | `1×` | Cópia exata do acerto | Não | Prioridade **Low** (nunca sobrescreve outros bônus); limpa ao recarregar |
| **Divisão Dano 0** | **Debilitação (Armas Primárias)** | `0%` | Elem. dividido | **Forçado** | `1×` | `Base Modificada` gatilho (`F³`) | Não | Arcano Primário; dispara com 10 acúmulos de status combinado |
| **Corpo a Corpo #1** | **Duplicação (Armas Brancas)** | `100%` (crítico Tier-1) | Mesmo | Nova rolagem | Herdado | Pré-CO (`0%` CO, `F¹`/`F²`) | Não | Pesados/glaives/ondas OK; bloqueia [Lacera](https://wfsim.app/weapons/Lacera)ção/Xata/Influência |
| **Corpo a Corpo #2** | **Influência (Armas Brancas)** | Fatia elem. | Proc propagado | **Forçado** | `1×` (HS `V₁`) | Pós-CO (`F₁·F₂` / `F₁·F₂²`) | Não | Propagação `20 m`; procs forçados de fatia `0%` ainda dão DoT completo |

---

## 2. Laceração Tóxica e Painéis Físicos Ocultos


### Regras Centrais, Corpo a Corpo 2× vs. Glaives Arremessadas 1×

**[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** (Saryn 3, `20 / 24 / 26 / 30% × Força`, 100% Tóxico forçado, estoura **Esporos Venenosos**, gera **Nuvem Contagiosa**):
1. **Corpo a Corpo `2×` vs. [Glaive](https://wfsim.app/weapons/Glaive) Arremessada `1×`**: Golpes diretos, varreduras e impactos no chão recebem **`2×` (`60% × Força`)**; **voos de glaive arremessada e detonações pesadas no ar** resolvem como acertos à distância (**`1×` / `30% × Força`**).
2. **Torso `1×` forçado e sem disparo por procs**: Rejeita todo dano originado de procs (**detonações Explosivas, arcos Elétricos e nuvens Gasosas nunca acionam [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica**).
3. **Lê sempre o comportamento de impacto ativo da arma**: Nunca consulta entidades de projétil → cria o desalinhamento de IPS oculto em 271 modos.
4. **Bônus pós-coalescência aplicam duas vezes**: Bônus incondicionais pós-coalescência (como **Formação de Valência** do Lavos) amplificam tanto o acerto primário quanto o parêntese reconstruído da **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica**.
5. **Trava de canal único em `+1,596.875%`**: Compartilhada com **Sussurro de Xata** — se qualquer canal modificado isolado exceder `15.96875×` (`511/32`), a normalização reescala todos os canais proporcionalmente para baixo.

#### Prova Resolvida: Por Que 30% de Laceração Tóxica Supera um Proc Tóxico Comum da Arma (+30.2% a 100% Força)

Arma hitscan: `100` Base, `+165%` Base (`2.65×`), `+90%` Glacial + `+90%` Tóxico (`2.80×`), `+55%` Facção (`F = 1.55`), `100%` Força (`30%` [Lacera](https://wfsim.app/weapons/Lacera)ção), acerto no corpo sem armadura:

| Componente | Cálculo | Acerto / Tique | Total em 6 Tiques | Facção |
| --- | --- | :---: | :---: | :---: |
| Base Modificada | `100 × 2.65` | `265.0` | — | — |
| Acerto Direto da Arma | `265 × 2.80 × 1.55` | **`1,150.1`** | — | `F¹` |
| DoT Tóxico Comum da Arma | `0.5 × 265 × 1.90 × 1.55²` | `604.8` | `3,629.0` | `F²` |
| Golpe Extra da [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | `F²` |
| **DoT Tóxico Forçado da [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** | `0.5 × 534.8 × 1.90 × 1.55` | **`787.5`** | **`4,724.9`** | **`F³`** |

Com `200%` de Força (`60%`), cada tique alcança `1,575.0` — **`2.6×`** um proc Tóxico comum.


### Por Que Cartões de Projétil e Laceração Tóxica Discordam

* **Armas hitscan e de feixe** causam dano diretamente a partir do painel de comportamento de impacto no nível da arma (cartão e comportamento são 100% idênticos).
* **Armas de projétil** (arcos, lançadores, virotes, armas de plasma, secundárias arremessáveis, glaives arremessadas) armazenam seu cartão, acerto direto e explosão em uma **entidade de projétil** separada. O comportamento de impacto não utilizado no nível da arma mantém um **modelo padrão de terços iguais (`33.3/33.3/33.3`)** ou uma **divisão herdada do molde-pai**.

```text
Parêntese do Cartão     = 1 + ΣElem% + (w_card_I × m_I + w_card_P × m_P + w_card_S × m_S)
Parêntese da Laceração  = 1 + ΣElem% + (w_hidden_I × m_I + w_hidden_P × m_P + w_hidden_S × m_S)
```

Mods elementais (`ΣElem%`) funcionam normalmente; **mods físicos e atributos IPS de Riven (`m_k`) escalam estritamente por `w_hidden`**.

#### Prova Resolvida: Akarius Prime (+120% Perfurante Adiciona 0% ao Foguete, +34.3% à Laceração Tóxica)

O cartão da **[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)** é **`100% Colisivo`**, mas o comportamento de impacto oculto é **`10% I / 80% P / 10% S`**. Com `100` base, `+180%` elementos (parêntese `2.80`), `F = 1.0`:

| Mod Adicionado | Parêntese Cartão | Acerto Foguete | Parêntese Oculto | [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica (30%) | vs. Base | Municiamento (25%) | vs. Base |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Base (`+180%` Elem) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% Colisivo** (**Pummel**) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% Perfurante** (**Bore**) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% Cortante** (**Maim**) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |


### Seis Padrões de Painel Oculto (271 Modos Desalinhados)

| Padrão Oculto | Modos | Fatia Oculta (I/P/S) | Armas Representativas |
| --- | :---: | :---: | --- |
| **Terços Iguais Padrão** | `182` | `33.3 / 33.3 / 33.3` | **[Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime)**, **[Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma)**, **[Zarr Kuva](https://wfsim.app/weapons/Kuva_Zarr)**, **[Boltor Prime](https://wfsim.app/weapons/Boltor_Prime)**, **[Laetum](https://wfsim.app/weapons/Laetum)** (Encarnado), **[Phenmor](https://wfsim.app/weapons/Phenmor)** (Base), **[Ayanga Kuva](https://wfsim.app/weapons/Kuva_Ayanga)**, **[Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)** (Carregado), **[Catchmoon](https://wfsim.app/weapons/catchmoon_primary)**, todas as 13 corpo a corpo arremessáveis / glaives |
| **Herdado Personalizado** | `49` | Específico da arma | **[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)** (`10/80/10`), **[Laetum](https://wfsim.app/weapons/Laetum)** Base (`10/80/10`), **[Felarx](https://wfsim.app/weapons/Felarx)** Base (`28/42/30`), **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)** (`75/15/10`), **[Chakkhurr Kuva](https://wfsim.app/weapons/Kuva_Chakkhurr)** (`37/29/34`), **[Tombfinger](https://wfsim.app/weapons/tombfinger_primary)** (`0/50/50`), **[Zymos](https://wfsim.app/weapons/Zymos)** (`43/10/47`), **[Velocitus](https://wfsim.app/weapons/Velocitus)** (`40/35/25`) |
| **Colisivo Puro** | `27` | `100 / 0 / 0` | **[Ogris Kuva](https://wfsim.app/weapons/Kuva_Ogris)**, **[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)**, **[Lanka](https://wfsim.app/weapons/Lanka)**, **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** (AoE Encarnado), **[Phenmor](https://wfsim.app/weapons/Phenmor)** (Encarnado), **[Angstrum Prisma](https://wfsim.app/weapons/Prisma_Angstrum)** (Encarnado), **[Miter](https://wfsim.app/weapons/Miter)** (Base), **[Bassocisto Coda](https://wfsim.app/weapons/Coda_Bassocyst)**, **[Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime)** (Alt) |
| **Elemental Puro (`0%` IPS)** | `10` | `0 / 0 / 0` | **[Astilla Prime](https://wfsim.app/weapons/Astilla_Prime)**, **[Felarx](https://wfsim.app/weapons/Felarx)** (Encarnado), **[Cedo Prime](https://wfsim.app/weapons/Cedo_Prime)** (Alt), **[Battacor](https://wfsim.app/weapons/Battacor)**, **[Corinth](https://wfsim.app/weapons/Corinth)** (Alt), **[Afentis](https://wfsim.app/weapons/Afentis)** (Base) — mods físicos adicionam `0%` |
| **Cortante Puro** | `2` | `0 / 0 / 100` | **[Komorex](https://wfsim.app/weapons/Komorex)**, **[Mandonel](https://wfsim.app/weapons/Mandonel)** (Base) — mods Cortantes aplicam-se a `100%` |
| **Perfurante Puro** | `1` | `0 / 100 / 0` | **[Harpak](https://wfsim.app/weapons/Harpak)** (Arpão de Disparo Alt.) |

### Trocas de Modo e Resets em Disparo Alternativo Atrasado

* **Trocas em Encarnado e Disparo Alt.**: **[Felarx](https://wfsim.app/weapons/Felarx)** (`28/42/30` → `0/0/0` Encarnado) · **[Laetum](https://wfsim.app/weapons/Laetum)** (`10/80/10` → `33/33/33`) · **[Phenmor](https://wfsim.app/weapons/Phenmor)** e **[Angstrum Prisma](https://wfsim.app/weapons/Prisma_Angstrum)** (`33/33/33` → `100% I`) · **[Miter](https://wfsim.app/weapons/Miter)** (`100% I` → `33/33/33`) · **[Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime)** (espinhos Tóxicos `60/10/30` vs Glacial/Ígneo/Elétrico `33/33/33`) · **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)** (`75/15/10` → `33/33/33` Alt) · **[Aeolak](https://wfsim.app/weapons/Aeolak)** (`33/33/33` → `37/29/34` Alt).
* **Corpo a Corpo Arremessáveis (**[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)**, **[Xoris](https://wfsim.app/weapons/Xoris)**, **[Marreta do Lobo](https://wfsim.app/weapons/Wolf_Sledge)**)**: Golpes usam o IPS do cartão + `2×` [Lacera](https://wfsim.app/weapons/Lacera)ção; arremessos/detonações viram `33/33/33` + `1×` [Lacera](https://wfsim.app/weapons/Lacera)ção.
* **Disparos Alternativos Atrasados (**[Plinx Tenet](https://wfsim.app/weapons/Tenet_Plinx)**, **[Bubônico](https://wfsim.app/weapons/Bubonico) / [Bubônico Coda](https://wfsim.app/weapons/Coda_Bubonico)**)**: O comportamento ativo reverte para o Primário antes da granada/vórtice explodir, portanto **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** avalia o painel do Disparo Primário.
* **Arch-Armas Atmosféricas**: A tabela de armas pesadas sobrescreve comportamentos base (ex.: **[Ayanga Kuva](https://wfsim.app/weapons/Kuva_Ayanga)** muda de `80% Cortante` para `33/33/33`).

---

## 3. Sussurro de Xata: Pacote Vinculado à Arma e Explosivo F³

### Duplicação de Ponto Fraco, Limite de 1 Void e Proteção de Devouring Attrition

**Sussurro de Xata** (Xaku 1, `20 / 22 / 24 / 26% × Força` Void, reduzido pela metade no espaço Archwing) constrói um pacote completo atribuído à arma:
1. **Único Golpe Extra que aplica pontos fracos e Acertos na Cabeça duas vezes**: Em um acerto de `1,000` base acertando cabeça `3×` com `F = 1.55` (acerto de `4,650`), **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** (`30%`, corpo `1×`) causa `2,162.3`, enquanto **Sussurro de Xata** (`26%`, segunda cabeça `3×`) causa **`5,621.9` (`2.60×` maior)**.
2. **Checagem única de status limitada a 1 acúmulo Void**: Mesmo com `400%` de Chance de Status, **Sussurro de Xata** aplica no máximo 1 proc Void por acerto.
3. **Proteção de Devouring Attrition**: Suprime o `21×` de não-crítico durante **Sussurro de Xata** para que ele nunca vire `441×`. Crítico plano (**Vingança Arcana**, Perfurante) pode fazer **Sussurro de Xata** dar crítico com CD base `1.0×` (ganhando dano apenas com CD plano como **Tenacious Bond** `+1.2×` ou **Glacial**).
4. **Ordem de espaços Helminth**: **Sussurro de Xata** e **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** se silenciam mutuamente enquanto resolvem na ordem dos espaços de habilidade (`Espaço 1/2` Xata antes do `Espaço 3` [Lacera](https://wfsim.app/weapons/Lacera)ção; `Espaço 4` Xata depois).

### Ramificação de Impacto Direto em Projéteis

* **Hitscan, feixes e corpo a corpo**: Lê o comportamento de impacto ativo da arma (igual à **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica**).
* **Armas de projétil**: Lê **apenas o painel de impacto direto do projétil** — evitando o desalinhamento de IPS oculto da **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** em acertos diretos, **mas ainda usando o painel de impacto direto em explosões radiais**. Exemplo: o AoE Encarnado da **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** é `70 Perfurante + 70 Ígneo`, enquanto seu impacto direto é `100% Colisivo` — logo, na explosão AoE, `+120% Colisivo` escala **Sussurro de Xata** para `2.2×` enquanto `+120% Perfurante` adiciona `0%`. Qualquer dano extra plano da arma divide-se igualmente entre os canais base positivos.

### Sinergia com Detonação Explosiva (Vizinhos em 5 m a F³)

Detonações **Explosivas** já carregam **`F²`** sem mods elementais (`parêntese = 1`). Como **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** e **Munição Elemental** rejeitam dano vindo de procs, **Sussurro de Xata é o único Golpe Extra acionado por detonações Explosivas** — adicionando **`F³`** e **restaurando todo o parêntese elemental/físico da arma**:
* **Expiração de acúmulo único em `1.5 s`**: Dispara 1 acerto de **Sussurro de Xata** por acúmulo expirado no hospedeiro sobrevivente (`0.30 × Base Modificada × F²`).
* **AoE Explosivo de `5 m` com 10 acúmulos ou ao morrer**: Todo vizinho sobrevivente em `5 m` recebe o acerto Explosivo agregado (`3.0 × Σbases × F²`) e dispara **1 acerto de Sussurro de Xata em `F³` + parêntese completo da arma**.

#### Prova Resolvida: 26% de Sussurro de Xata via Explosivo de 10 Acúmulos Supera a Própria Explosão (+13%)

`265` Base Modificada (`100` + `+165%`), `+180%` elementos (`2.80×`), `+55%` Facção (`F = 1.55`), `100%` Força (`26%` Xata):
```text
AoE Explosivo 10 acúm. no vizinho a 5 m (F², sem elem)       = 3.0 × 265 × 1.55²            = 1,910.0
Sussurro de Xata nesse vizinho (F³ + parêntese 2.80×)        = 1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2
```
Esse único acerto Void de `26%` (`2,155.2`) bate o Explosivo de 10 acúmulos (`1,910.0`) em **13%**, é **`4.65×`** maior que **Sussurro de Xata** em um tiro direto no corpo (`463.5`), e gera uma bolha Void que puxa os tiros seguintes de volta para o grupo.


---

## 4. A Família Munição Elemental (Todas as 6 Fontes)

**Caminho da Seda** (Oraxia 4), **Municiamento** (Cyte-09 2), **Runa Daemonium** (passiva do Uriel), **Sangodae** (passiva da Narin), **Gastroparesia** (ampliação do Grendel) e Recarga Ativa da **[Reconifex](https://wfsim.app/weapons/Reconifex)** passam todas por **um único manipulador compartilhado de Munição Elemental** e disputam **um espaço por arma de fogo** (junto com Decretos de Duviri e a bênção de `50%` Glacial de Yuvan Peak).

### Fluxo Compartilhado de Cópia Direta e Quantização 1/32

1. **Copia o acerto aplicado diretamente (zero desalinhamento de IPS oculto)**: [Soma](https://wfsim.app/weapons/Soma) as frações de dano quantizadas em `1/32` (passos de `0.03125`) nos canais físico/elemental/Void/Tau (excluindo Finalizador/Cinemático). Em uma arma de terços iguais (`33.3% × 3`), cada canal quantiza para `11/32`, somando `33/32 = 1.03125` — um ganho gratuito de **`+3.125%`**.
2. **100% status forçado e escada `F² / F³`**: Puxa todos os mods elementais da arma para a base do DoT (no Gasoso de **Gastroparesia**, todos os elementos da arma entram na base do Golpe Extra de `75%`, enquanto o tique Gasoso externo lê apenas bônus literais de Gasoso como **Leaded Gas**).
3. **Ponto fraco travado em `1×` e críticos bloqueados**: Mesmo bônus planos de Chance Crítica de Warframes não fazem **Munição Elemental** dar crítico.
4. **Apenas armas de fogo Primárias/Secundárias em forma base**: Suprimida em **Formas Encarnadas** (a Forma Base continua elegível); bloqueia corpo a corpo, Arch-Armas, detonações Explosivas e Golpes Extras de script (**[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** e **Sussurro de Xata** rodam em paralelo com o bônus vencedor de Munição Elemental).
5. **Sem proxy de acerto em ponto fraco**: Abates finais não acumulam **Precisão Letal**, **Galvanized Scope/Crosshairs** nem **Recuo Estratégico** do Cyte-09.

### Matriz Completa dos 6 Membros e Pilha de Prioridade (`Max > Medium > Low`)

Apenas **um** bônus de Munição Elemental fica ativo por arma de fogo, escolhido por nível (`Max > Medium > Low`, e depois pela maior fatia resolvida dentro de `Medium`; bônus de menor prioridade voltam automaticamente quando o de maior prioridade expira):

| Propriedade | **Caminho da Seda** (Oraxia 4) | **Municiamento** (Cyte-09 2) | **Runa Daemonium** (Uriel) | **Sangodae** (Narin) | **Gastroparesia** (Grendel) | Recarga **[Reconifex](https://wfsim.app/weapons/Reconifex)** |
| --- | --- | --- | --- | --- | --- | --- |
| **Elemento** | **Tóxico** | Selecionável (**10**) | **Ígneo** (+ Cadência de Tiro) | **Glacial** | **Gasoso** | **Ígneo** |
| **Fatia Base** | `40%` (`80%` na parede) | `25%` (`50%` Snipers / **[Neutralizador](https://wfsim.app/weapons/Neutralizer)**) | `30%` (+`30%` FR) | Fixo `50%` | `15%`/inimigo (`75%` com 5) | Fixo `25%` |
| **Escala com Força** | **Sim** | **Sim** (fixado na conjuração) | **Sim** (`100%` se subsumido) | **Não** (`15 s` fixo) | **Não** (nível × estômago) | **Não** |
| **Compartilhável** | Próprio | **Esquadrão** (2 caixas) | **Esquadrão** (`10 s × Dur`) | Próprio / runa do cliente | Próprio | Próprio |
| **Baterias e Tomos** | **Sim** | **Excluídos** (**[Nataruk](https://wfsim.app/weapons/Nataruk)**, **[Fulmin](https://wfsim.app/weapons/Fulmin)**, **[Shedu](https://wfsim.app/weapons/Shedu)**, **[Bubônico](https://wfsim.app/weapons/Bubonico)**, **[Cycron](https://wfsim.app/weapons/Cycron)**, **[Plinx](https://wfsim.app/weapons/Plinx)**, **[Basmu](https://wfsim.app/weapons/Basmu)**, **[Rifle de Fluxo](https://wfsim.app/weapons/Flux_Rifle)**, **Pax Charge**, **[Grimório](https://wfsim.app/weapons/Grimoire)**) | **Sim** | **Sim** | **Sim** | N/A |
| **Formas Encarnadas** | **Excluídas** | **Excluídas** | **Excluídas** (**FR segue ativa**) | **Excluídas** | **Excluídas** | N/A |
| **Limpa ao Recarregar** | Não | **Sim** | Não | Não | Não (com estômago > 0) | **Sim** |
| **Prioridade do Espaço** | **Max (`1º`)** | Medium (`2º`) | Medium (`2º`) | Medium (`2º`) | Medium (`2º`) | **Low (`3º`)** |

* **Bônus dividido do Uriel**: A Cadência de Tiro `+30% × Força` da **Runa Daemonium** é um bônus padrão separado de Cadência de Tiro (aditivo com mods de FR) — ela continua ativa mesmo em **Formas Encarnadas** e mesmo quando **Caminho da Seda** sobrescreve o espaço de Munição Elemental.
* **Municiamento e arcos sem bateria**: Arcos sem bateria (**[Pavor](https://wfsim.app/weapons/Dread)**, **[Cinta](https://wfsim.app/weapons/Cinta)**, **[Paris Prime](https://wfsim.app/weapons/Paris_Prime)**) e **[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)** usam reserva de munição e **recebem** Municiamento; **[Nataruk](https://wfsim.app/weapons/Nataruk)** (marcada como bateria) e Kitguns com **Pax Charge** não recebem.

### Acid Shells e Cadeias de Explosão de Cadáveres (`F¹ → F² → F³`)

Na **[Sobek](https://wfsim.app/weapons/Sobek) / [Sobek Kuva](https://wfsim.app/weapons/Kuva_Sobek)**, **Acid Shells** detona alvos abatidos causando `450 Corrosivo + 45% da Vida Máxima Base do Inimigo como Explosivo` em um raio de `10 m` (queda linear, `0%` crítico, `0%` status). Como a explosão é atribuída à arma:
1. **A explosão escala `F¹`, Golpes Extras `F²`, DoTs de Golpes Extras `F³`**: Vizinhos sobreviventes acionam **Sussurro de Xata**, **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** e a **Munição Elemental** ativa diretamente sobre a explosão de `45% da Vida Máx.`.
2. **Abates diretos de Golpe Extra encadeiam; abates por status não (Atualização 44.1.3)**: Abates diretos da explosão ou de Golpes Extras detonam imediatamente o **Acid Shells** do vizinho; mortes causadas depois por status/DoT vindo de um Golpe Extra do **Acid Shells** não reacendem **Acid Shells**.

---

## 5. Divisão de Status com Dano 0: Debilitação (Armas Primárias) vs. Sobrecarga (Armas Secundárias)

Contra alvos com **10 acúmulos** de um status combinado, **Debilitação (Armas Primárias)** gera um **Golpe Extra de `0%` de dano** forçando 1 elemento base constituinte aleatório (`50/50`, sem consumir os acúmulos combinados):

| Combinado em 10 Acúmulos | Divisão Base `50/50` |
| --- | :---: |
| **Explosivo** / **Radioativo** / **Gasoso** | Ígneo ou Glacial · Ígneo ou Elétrico · Ígneo ou Tóxico |
| **Magnético** / **Viral** / **Corrosivo** | Glacial ou Elétrico · Glacial ou Tóxico · Elétrico ou Tóxico |

* **Retorno à base em dano 0 + `F³`**: Lê a `Base Modificada` do acerto gatilho (sem mods elementais) enquanto ainda aplica **`F³`**.
* **Descarta a parte atingida**: Constrói um pacote novo sem copiar cabeça/ponto fraco (**Sobrecarga (Armas Secundárias)** altera o pacote existente e mantém sua parte atingida).
* **Deduplicado por callback**: Vários elementos combinados válidos sorteando o mesmo elemento base em um único acerto aplicam no máximo 1 acúmulo daquele elemento (elementos diferentes sorteados aplicam juntos).

---

## 6. Arcanos de Golpe Extra Corpo a Corpo: Divisão de Dois Snapshots

**Duplicação (Armas Brancas)** e **Influência (Armas Brancas)** comportam-se como opostos espelhados porque capturam **dois snapshots diferentes** do golpe:

```text
Melee Swing (Stance / Heavy / Follow-Through)
  |-- Snapshot #1 (Pre-Step1: 0% CO, no Faction, unrolled Crit)
  |     --> Melee Duplicate (Tier-1 yellow crit only): 0% CO, F^1 hit / F^2 DoT, fresh crit/status
  v
Step 1: Apply CO + Faction F1 + Weakpoint + Crit Roll
  |-- Snapshot #2 (Post-Step1: carries V1 CO, F1, V1 Weakpoint, Crit)
        --> Melee Influence (20m on Elec proc): F1*F2 direct / F1*F2^2 DoT (F^3 same faction)
            (0%-share forced elemental procs deal 0 direct, yet full-base DoT)
```

### Duplicação (Armas Brancas): Repetição em Crítico Amarelo Tier-1 e 0% CO
No Nível 5 (`100%` de chance), repete o golpe em **acertos críticos amarelos exatos de Tier 1**:
1. **Trava estrita de Tier 1 após todos os bônus críticos**: Rejeita não-críticos e críticos laranja/vermelhos (`Tier ≥ 2`). **Blood Rush**, **Progressão Colérica**, **Vingança Arcana**, **Perfurante** (`+5%–+25%`) e upgrades de tier **Vigilante** resolvem *antes* da trava (logo, um upgrade amarelo→laranja do Vigilante desqualifica a duplicação).
2. **Ampla elegibilidade**: Cobre ataques leves, ataques pesados, **ricochetes e detonações pesadas de glaives arremessadas**, disparos de lâmina-arma, adagas da **[Quassus](https://wfsim.app/weapons/Quassus)** e ondas de energia corpo a corpo (**[Lâmina Exaltada](https://wfsim.app/weapons/Exalted_Blade)**, **[Vendaval Desértico](https://wfsim.app/weapons/Desert_Wind)**, **[Syam](https://wfsim.app/weapons/Syam)**, **[Corufell](https://wfsim.app/weapons/Corufell)**, **[Ódio](https://wfsim.app/weapons/Hate)** Encarnado). Ondas radiais de impacto no chão (`0%` crítico base) exigem bônus planos de crítico.
3. **`0%` Condition Overload no Acerto 2**: Repete o snapshot Pré-Passo 1 como um acerto tipado como DoT — pulando **Condition Overload** enquanto mantém **Pressure Point**, multiplicadores de postura/pesado, continuidade e pontos fracos.
4. **Facção uma vez (`F¹`/`F²`) e zero gatilhos cruzados**: Nova rolagem de crítico e status, `+0` combo, dispara **Shattering Impact** novamente e **nunca dispara [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica, Sussurro de Xata, Influência (Armas Brancas) ou a si mesmo**.

### Influência (Armas Brancas): Snapshot Pós-CO, Procs de Fatia 0% e Propagação F³
`20%` de chance em um proc Elétrico corpo a corpo para abrir uma janela de propagação de **`18 s` e `20 m`** (ignora linha de visão; não pode ser renovada enquanto ativa):
1. **Propaga todos os 10 status elementais** (incluindo procs elementais forçados de postura/ataque pesado). Exclui IPS físico, Void, Suspenso e todos os procs de Golpes Extras de script (**[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica**, **Sussurro de Xata** e **Munição Elemental** nunca abrem nem se propagam pela Influência).
2. **Fixa uma vez os multiplicadores da vítima primária `V₁` (`B₁`)**: O **Condition Overload**, acerto na cabeça corpo a corpo (`3×`), crítico e `F₁` de `V₁` ficam gravados em `B₁`. Vizinhos `V₂` recebem um acerto de torso `1×` sem reavaliar CO e sem rerrolar crítico.
3. **Procs forçados de fatia `0%` ainda propagam DoTs de base completa**:
   ```text
   Direto Propagado = (B₁ × F₂) × fatia elemental         (F₁·F₂ = F² mesma facção; 0 se fatia for 0%)
   DoT Propagado    = fixa (B₁ × F₂) inteiro, tique × F₂  (ignora fatia; F₁·F₂² = F³ mesma facção)
   ```

> [!BUILD]
> Combine **Duplicação (Armas Brancas)** com builds de **Pressure Point** / dano base ajustadas perto de `100%` de Chance Crítica (evitando ultrapassar para críticos laranja e conjuntos Vigilante); combine **Influência (Armas Brancas)** com **Condition Overload** + **Facção** (`F³`) + posturas com procs elementais forçados, pois mesmo procs forçados de fatia `0%` propagam DoTs com força total em `20 m`.

---

## 7. Mitos Comuns vs. Realidade

> [!MYTH]
> **Myth**: Sussurro de Xata e [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica compartilham o mesmo desalinhamento de painel físico oculto em armas de projétil.
> **Reality**: Apenas **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** lê o comportamento de impacto oculto da arma (`271` modos). **Sussurro de Xata** lê o **painel de impacto direto do projétil** (batendo com acertos diretos, mas também lendo o IPS do impacto direto em explosões radiais como a **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Encarnado). **Munição Elemental** copia o acerto aplicado diretamente sem nenhum desalinhamento.

> [!MYTH]
> **Myth**: Glaives arremessadas recebem o multiplicador corpo a corpo de `2×` da [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica.
> **Reality**: Golpes diretos, varreduras e impactos no chão recebem `2×` (`60% × Força`); **voos de glaives arremessadas e detonações pesadas no ar** resolvem como acertos à distância (`1×`, `30% × Força`) usando o painel de arremesso `33.3/33.3/33.3`.

> [!MYTH]
> **Myth**: Abates na cabeça finalizados por Sussurro de Xata ou Municiamento acumulam Precisão Letal, Galvanized Scope ou Recuo Estratégico do Cyte-09.
> **Reality**: Ambos constroem pacotes de script sem proxy de acerto em ponto fraco. Abates padrão (**Impiedade**, **Galvanized Chamber**) e checagens simples de parte da cabeça (**Pax Bolt**, **[Perigale](https://wfsim.app/weapons/Perigale)**) creditam normalmente, enquanto abates em ponto fraco com proxy de acerto (**Precisão Letal**, **Galvanized Scope/Crosshairs**, **Recuo Estratégico**) não creditam.

> [!MYTH]
> **Myth**: Sussurro de Xata acima de 100% de status aplica múltiplos procs Void ou eleva Devouring Attrition ao quadrado para `441×`.
> **Reality**: **Sussurro de Xata** executa uma única checagem de status limitada a **1 proc Void por acerto**, e suprime **Devouring Attrition** durante sua execução para que `21×` seja herdado uma vez e nunca elevado ao quadrado.

> [!MYTH]
> **Myth**: Duplicação (Armas Brancas) funciona apenas em ataques leves e copia Condition Overload para o Acerto 2.
> **Reality**: **Duplicação (Armas Brancas)** dispara em qualquer **crítico amarelo exato de Tier 1** (incluindo pesados, glaives arremessadas, lâminas-arma, **[Quassus](https://wfsim.app/weapons/Quassus)** e ondas de energia), repete o snapshot Pré-CO (**`0%` Condition Overload**, acerto `F¹`) e não pode disparar **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica**, **Sussurro de Xata** ou **Influência (Armas Brancas)**.

> [!MYTH]
> **Myth**: Um proc elemental forçado com fatia `0%` causa zero DoT quando propagado por Influência (Armas Brancas).
> **Reality**: Ele causa `0` de dano direto propagado nos vizinhos em `20 m`, mas o proc propagado fixa a base **completa** do acerto no alvo primário (CO de `V₁`, ponto fraco, crítico e **`F³`** em grupos da mesma facção).

> [!MYTH]
> **Myth**: A escala de parêntese elemental em [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica e Sussurro de Xata não tem limite.
> **Reality**: Se qualquer canal de dano modificado isolado exceder `15.96875×` (`511/32`) durante a reconstrução do parêntese, a normalização trava esse canal e reduz proporcionalmente todos os outros canais.

---

## 8. Resumo de Referência Rápida

| Pergunta | Resposta |
| --- | --- |
| Quantas vezes o Dano de Facção é aplicado? | Acerto da arma `F¹` → Golpe Extra `F²` → DoT do Golpe Extra **`F³`** (**Sussurro de Xata via Explosivo** bate `F³` direto). |
| Por que DoTs de Golpes Extras superam DoTs da arma? | Golpes Extras com dano substituem `Base Modificada` pelo próprio Golpe Extra, trazendo todos os mods elementais para a base do DoT mais `F³`. |
| Por que abates na cabeça de Sussurro de Xata / Municiamento pulam Precisão Letal? | Golpes Extras de script não carregam proxy de acerto em ponto fraco, então checagens com proxy (**Precisão Letal**, **Galv. Scope**, **Recuo Estratégico**) não os creditam. |
| Como [Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica, Sussurro de Xata e Munição Elemental diferem em projéteis? | **[Lacera](https://wfsim.app/weapons/Lacera)ção Tóxica** lê o IPS oculto da arma (`271` modos; glaives arremessadas `1×`); **Sussurro de Xata** lê o painel direto do projétil (mesmo em AoE); **Munição Elemental** copia o acerto quantizado diretamente. |
| Múltiplos bônus de Munição Elemental acumulam ou funcionam em Forma Encarnada? | **Não** — todos os 6 dividem **1 espaço** (`Caminho da Seda` > `Municiamento`/`Daemonium`/`Sangodae`/`Gastroparesia` > `Reconifex`) e param em Formas Encarnadas (a **Cadência de Tiro da Runa Daemonium** continua ativa em ambos). |
| Como Acid Shells interage com Golpes Extras na [Sobek](https://wfsim.app/weapons/Sobek)? | A explosão escala `F¹` e dispara Golpes Extras em `F²` (DoT `F³`) nos vizinhos; abates diretos de Golpes Extras encadeiam Acid Shells, abates por status não (Atualização 44.1.3). |
| Qual Golpe Extra dispara a partir de detonações Explosivas? | **Apenas Sussurro de Xata** — disparando tanto nas expirações de `1.5 s` quanto em cada vizinho sobrevivente em `5 m` com `F³` + parêntese restaurado da arma. |
| Por que Duplicação (Armas Brancas) e Influência (Armas Brancas) agem tão diferente? | **Duplicação** repete Pré-CO (`0%` CO, `F¹`, só amarelo Tier-1, sem gatilhos cruzados); **Influência** propaga Pós-CO em `20 m` (`F²` direto, DoT `F³` de base completa mesmo em procs forçados de fatia `0%`). |

## Appendix: Complete Weapon Hidden Physical Panel Index

### Custom Inherited Hidden IPS (49)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Aeolak](https://wfsim.app/weapons/Aeolak) | Alt-Fire | Primary | 60% / 10% / 30% | 37% / 29% / 34% |
| [Akarius](https://wfsim.app/weapons/Akarius) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [Alternox](https://wfsim.app/weapons/Alternox) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [Arbucep](https://wfsim.app/weapons/Arbucep) | — | Archgun | 0% / 0% / 0% | 40% / 35% / 25% |
| [Attica](https://wfsim.app/weapons/Attica) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime) | Base | Secondary | 5% / 55% / 40% | 15% / 70% / 15% |
| [Basmu](https://wfsim.app/weapons/Basmu) | — | Primary | 0% / 0% / 0% | 35% / 35% / 30% |
| [Bubônico](https://wfsim.app/weapons/Bubonico) | Base | Primary | 4.9% / 31.7% / 46.3% | 40% / 35% / 25% |
| [Buzlok](https://wfsim.app/weapons/Buzlok) | Base | Primary | 50% / 40% / 10% | 80% / 15% / 5% |
| [Chakkhurr Kuva](https://wfsim.app/weapons/Kuva_Chakkhurr) | — | Primary | 100% / 0% / 0% | 37% / 29% / 34% |
| [Corvas Prime](https://wfsim.app/weapons/Corvas_Prime) | — | Archgun | 44.8% / 0% / 0% | 80% / 10% / 10% |
| [Detron Mara](https://wfsim.app/weapons/Mara_Detron) | — | Secondary | 0% / 0% / 0% | 50% / 25% / 25% |
| [Diplos Tenet](https://wfsim.app/weapons/Tenet_Diplos) | Aimed | Secondary | 40% / 32% / 28% | 43% / 10% / 47% |
| [Euphona Prime](https://wfsim.app/weapons/Euphona_Prime) | — | Secondary | 90% / 5% / 5% | 10% / 80% / 10% |
| [Felarx](https://wfsim.app/weapons/Felarx) | Base | Primary | 20% / 36% / 44% | 28% / 42% / 30% |
| [Fluctus](https://wfsim.app/weapons/Fluctus) | — | Archgun | 20% / 10% / 70% | 10% / 10% / 80% |
| [Fulmin](https://wfsim.app/weapons/Fulmin) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [Fulmin Prime](https://wfsim.app/weapons/Fulmin_Prime) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [Grattler](https://wfsim.app/weapons/Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [Grattler Kuva](https://wfsim.app/weapons/Kuva_Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [Gremlins Gêmeas](https://wfsim.app/weapons/Twin_Gremlins) | — | Secondary | 33.3% / 33.3% / 33.3% | 10% / 70% / 20% |
| [Gremlins Gêmeas Prisma](https://wfsim.app/weapons/Prisma_Twin_Gremlins) | — | Secondary | 11% / 47% / 42% | 10% / 70% / 20% |
| [Grimório](https://wfsim.app/weapons/Grimoire) | Alt-Fire | Secondary | 0% / 0% / 0% | 43% / 10% / 47% |
| [Harpak](https://wfsim.app/weapons/Harpak) | Base | Primary | 10% / 75% / 15% | 75% / 15% / 10% |
| [Hema](https://wfsim.app/weapons/Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [Hema Coda](https://wfsim.app/weapons/Coda_Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |
| [Laetum](https://wfsim.app/weapons/Laetum) | Base | Secondary | 40% / 0% / 60% | 10% / 80% / 10% |
| [Nagantaka](https://wfsim.app/weapons/Nagantaka) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [Onos](https://wfsim.app/weapons/Onos) | — | Secondary | 0% / 100% / 0% | 30% / 70% / 0% |
| [Riot-848](https://wfsim.app/weapons/Riot-848) | — | Secondary | 0% / 100% / 0% | 25% / 25% / 50% |
| [Shedu](https://wfsim.app/weapons/Shedu) | — | Primary | 0% / 0% / 0% | 40% / 35% / 25% |
| [Spira](https://wfsim.app/weapons/Spira) | — | Secondary | 10% / 60% / 30% | 10% / 85% / 5% |
| [Steflos](https://wfsim.app/weapons/Steflos) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [Steflos Prime](https://wfsim.app/weapons/Steflos_Prime) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [Tombfinger](https://wfsim.app/weapons/tombfinger_primary) | — | Primary | 72.9% / 0% / 0% | 0% / 50% / 50% |
| [Tombfinger](https://wfsim.app/weapons/tombfinger_secondary) | — | Secondary | 42.5% / 26.6% / 0% | 0% / 50% / 50% |
| [Trumna](https://wfsim.app/weapons/Trumna) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [Trumna Prime](https://wfsim.app/weapons/Trumna_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [Velocitus](https://wfsim.app/weapons/Velocitus) | — | Archgun | 25% / 25% / 25% | 40% / 35% / 25% |
| [Zakti](https://wfsim.app/weapons/Zakti) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [Zakti Prime](https://wfsim.app/weapons/Zakti_Prime) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [Zhuge](https://wfsim.app/weapons/Zhuge) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [Zhuge Prime](https://wfsim.app/weapons/Zhuge_Prime) | — | Primary | 20% / 45% / 35% | 15% / 70% / 15% |
| [Zymos](https://wfsim.app/weapons/Zymos) | — | Secondary | 40% / 60% / 0% | 43% / 10% / 47% |

### Pure Impact (100% / 0% / 0%) (27)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Angstrum](https://wfsim.app/weapons/Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Angstrum Prisma](https://wfsim.app/weapons/Prisma_Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Bassocisto Coda](https://wfsim.app/weapons/Coda_Bassocyst) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Buzlok](https://wfsim.app/weapons/Buzlok) | Alt-Fire | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [EFV-8 Marte](https://wfsim.app/weapons/EFV-8_Mars) | Charged | Secondary | 26.7% / 73.3% / 0% | 100% / 0% / 0% |
| [Enkaus](https://wfsim.app/weapons/Enkaus) | Alt-Fire | Primary | 0% / 25% / 0% | 100% / 0% / 0% |
| [Epitaph](https://wfsim.app/weapons/Epitaph) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [Lanka](https://wfsim.app/weapons/Lanka) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Latron](https://wfsim.app/weapons/Latron) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [Latron Prime](https://wfsim.app/weapons/Latron_Prime) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [Latron Quimérica](https://wfsim.app/weapons/Latron_Wraith) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [Miter](https://wfsim.app/weapons/Miter) | Charged | Primary | 5% / 5% / 90% | 100% / 0% / 0% |
| [Nagantaka](https://wfsim.app/weapons/Nagantaka) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [Ogris](https://wfsim.app/weapons/Ogris) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Ogris Kuva](https://wfsim.app/weapons/Kuva_Ogris) | — | Primary | 70% / 30% / 0% | 100% / 0% / 0% |
| [Panthera](https://wfsim.app/weapons/Panthera) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [Penta](https://wfsim.app/weapons/Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Penta Carmesim](https://wfsim.app/weapons/Carmine_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Penta Secura](https://wfsim.app/weapons/Secura_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Phenmor](https://wfsim.app/weapons/Phenmor) | Incarnon | Primary | 0% / 0% / 57.1% | 100% / 0% / 0% |
| [Purgator 1](https://wfsim.app/weapons/Purgator_1) | — | Primary | 45% / 55% / 0% | 100% / 0% / 0% |
| [Tonkor](https://wfsim.app/weapons/Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [Tonkor Kuva](https://wfsim.app/weapons/Kuva_Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [Vulklok](https://wfsim.app/weapons/Vulklok) | — | Companion | 0% / 0% / 0% | 100% / 0% / 0% |

### Pure Elemental — 0% Physical (0% / 0% / 0%) (10)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Afentis](https://wfsim.app/weapons/Afentis) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |
| [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |
| [Astilla](https://wfsim.app/weapons/Astilla) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [Astilla Prime](https://wfsim.app/weapons/Astilla_Prime) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [Battacor](https://wfsim.app/weapons/Battacor) | — | Primary | 0% / 36.4% / 0% | 0% / 0% / 0% |
| [Cedo](https://wfsim.app/weapons/Cedo) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [Cedo Prime](https://wfsim.app/weapons/Cedo_Prime) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [Corinth](https://wfsim.app/weapons/Corinth) | Alt-Fire | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [Felarx](https://wfsim.app/weapons/Felarx) | Incarnon | Primary | 33.3% / 0% / 0% | 0% / 0% / 0% |
| [Scyotid](https://wfsim.app/weapons/Scyotid) | Base | Secondary | 0% / 20% / 0% | 0% / 0% / 0% |

### Pure Slash (0% / 0% / 100%) (2)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Komorex](https://wfsim.app/weapons/Komorex) | — | Primary | 10% / 42% / 48% | 0% / 0% / 100% |
| [Mandonel](https://wfsim.app/weapons/Mandonel) | — | Archgun | 0% / 22.2% / 0% | 0% / 0% / 100% |

### Pure Puncture (0% / 100% / 0%) (1)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Harpak](https://wfsim.app/weapons/Harpak) | Alt-Fire | Primary | 40% / 50% / 10% | 0% / 100% / 0% |

### Default Equal Thirds (33.3% / 33.3% / 33.3%) (182)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Acceltra](https://wfsim.app/weapons/Acceltra) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Acrid](https://wfsim.app/weapons/Acrid) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Aegrit](https://wfsim.app/weapons/Aegrit) | — | Secondary | 50% / 20% / 30% | 33.3% / 33.3% / 33.3% |
| [Aeolak](https://wfsim.app/weapons/Aeolak) | Base | Primary | 25% / 38.3% / 28.3% | 33.3% / 33.3% / 33.3% |
| [Afentis](https://wfsim.app/weapons/Afentis) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [Akbolto](https://wfsim.app/weapons/Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Akbolto Prime](https://wfsim.app/weapons/Akbolto_Prime) | — | Secondary | 10% / 86% / 4% | 33.3% / 33.3% / 33.3% |
| [Akbolto Telos](https://wfsim.app/weapons/Telos_Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Aksondol](https://wfsim.app/weapons/Aksondol) | — | Secondary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [Alternox](https://wfsim.app/weapons/Alternox) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Angstrum](https://wfsim.app/weapons/Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Angstrum Prisma](https://wfsim.app/weapons/Prisma_Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Atomos](https://wfsim.app/weapons/Atomos) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Ayanga Kuva](https://wfsim.app/weapons/Kuva_Ayanga) | — | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Ballistica](https://wfsim.app/weapons/Ballistica) | Charged | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Ballistica](https://wfsim.app/weapons/Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [Ballistica Rakta](https://wfsim.app/weapons/Rakta_Ballistica) | Charged | Secondary | 5% / 90% / 5% | 33.3% / 33.3% / 33.3% |
| [Ballistica Rakta](https://wfsim.app/weapons/Rakta_Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [Bolto](https://wfsim.app/weapons/Bolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Boltor](https://wfsim.app/weapons/Boltor) | Base | Primary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Boltor](https://wfsim.app/weapons/Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [Boltor Telos](https://wfsim.app/weapons/Telos_Boltor) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Boltor Telos](https://wfsim.app/weapons/Telos_Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [Bramma Kuva](https://wfsim.app/weapons/Kuva_Bramma) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Bubônico](https://wfsim.app/weapons/Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Bubônico Coda](https://wfsim.app/weapons/Coda_Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cantiga](https://wfsim.app/weapons/Cantare) | — | Secondary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [Castanas](https://wfsim.app/weapons/Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Castanas Sancti](https://wfsim.app/weapons/Sancti_Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Catchmoon](https://wfsim.app/weapons/catchmoon_primary) | — | Primary | 41.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Catchmoon](https://wfsim.app/weapons/catchmoon_secondary) | — | Secondary | 36.5% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cerata](https://wfsim.app/weapons/Cerata) | Throw | Melee | 16.4% / 19.4% / 25.9% | 33.3% / 33.3% / 33.3% |
| [Cernos](https://wfsim.app/weapons/Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Cernos Mutalista](https://wfsim.app/weapons/Mutalist_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Cernos Prime](https://wfsim.app/weapons/Cernos_Prime) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Cernos Probóscide](https://wfsim.app/weapons/Proboscis_Cernos) | — | Primary | 37% / 11% / 52% | 33.3% / 33.3% / 33.3% |
| [Cernos Rakta](https://wfsim.app/weapons/Rakta_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Cestra](https://wfsim.app/weapons/Cestra) | Base | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Cestra](https://wfsim.app/weapons/Cestra) | Incarnon | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Cestras Duplas](https://wfsim.app/weapons/Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Cestras Duplas Secura](https://wfsim.app/weapons/Secura_Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Cinta](https://wfsim.app/weapons/Cinta) | — | Primary | 0% / 80% / 20% | 33.3% / 33.3% / 33.3% |
| [Corinth Prime](https://wfsim.app/weapons/Corinth_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cortege](https://wfsim.app/weapons/Cortege) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cyanex](https://wfsim.app/weapons/Cyanex) | Alt-Fire | Secondary | 4% / 42% / 54% | 33.3% / 33.3% / 33.3% |
| [Cyanex](https://wfsim.app/weapons/Cyanex) | Base | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Daikyu](https://wfsim.app/weapons/Daikyu) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [Dera](https://wfsim.app/weapons/Dera) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [Dera Vandalizada](https://wfsim.app/weapons/Dera_Vandal) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [Desespero](https://wfsim.app/weapons/Despair) | Base | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Desespero](https://wfsim.app/weapons/Despair) | Incarnon | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Detron](https://wfsim.app/weapons/Detron) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Detron Tenet](https://wfsim.app/weapons/Tenet_Detron) | Alt-Fire | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Detron Tenet](https://wfsim.app/weapons/Tenet_Detron) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Diplos Tenet](https://wfsim.app/weapons/Tenet_Diplos) | Base | Secondary | 40% / 32% / 28% | 33.3% / 33.3% / 33.3% |
| [Drakgoon](https://wfsim.app/weapons/Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [Drakgoon Kuva](https://wfsim.app/weapons/Kuva_Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [Envoy Tenet](https://wfsim.app/weapons/Tenet_Envoy) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Exergis](https://wfsim.app/weapons/Exergis) | — | Primary | 3.7% / 22.2% / 48.1% | 33.3% / 33.3% / 33.3% |
| [Falcor](https://wfsim.app/weapons/Falcor) | Throw | Melee | 8% / 16% / 32% | 33.3% / 33.3% / 33.3% |
| [Ferrox](https://wfsim.app/weapons/Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Ferrox Tenet](https://wfsim.app/weapons/Tenet_Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Fusilai](https://wfsim.app/weapons/Fusilai) | Base | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [Fusilai](https://wfsim.app/weapons/Fusilai) | Semi-Auto | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [Gammacor](https://wfsim.app/weapons/Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Gammacor Synoid](https://wfsim.app/weapons/Synoid_Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Glaive](https://wfsim.app/weapons/Glaive) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [Glaive Prime](https://wfsim.app/weapons/Glaive_Prime) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [Gorgon](https://wfsim.app/weapons/Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [Gorgon Prisma](https://wfsim.app/weapons/Prisma_Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [Gorgon Quimérica](https://wfsim.app/weapons/Gorgon_Wraith) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [Grimório](https://wfsim.app/weapons/Grimoire) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Halikar](https://wfsim.app/weapons/Halikar) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Halikar Quimérica](https://wfsim.app/weapons/Halikar_Wraith) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Helstrum](https://wfsim.app/weapons/Helstrum) | — | Companion | 55% / 45% / 0% | 33.3% / 33.3% / 33.3% |
| [Higasa](https://wfsim.app/weapons/Higasa) | — | Primary | 0% / 60% / 40% | 33.3% / 33.3% / 33.3% |
| [Hikou](https://wfsim.app/weapons/Hikou) | — | Secondary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [Hikou Prime](https://wfsim.app/weapons/Hikou_Prime) | — | Secondary | 10% / 85% / 5% | 33.3% / 33.3% / 33.3% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Javlok](https://wfsim.app/weapons/Javlok) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [Javlok](https://wfsim.app/weapons/Javlok) | Base | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kestrel](https://wfsim.app/weapons/Kestrel) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [Kestrel Prime](https://wfsim.app/weapons/Kestrel_Prime) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [Kompressa](https://wfsim.app/weapons/Kompressa) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kulstar](https://wfsim.app/weapons/Kulstar) | — | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kunai](https://wfsim.app/weapons/Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Kunai](https://wfsim.app/weapons/Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [Kunai-MK1](https://wfsim.app/weapons/MK1-Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Kunai-MK1](https://wfsim.app/weapons/MK1-Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [Laetum](https://wfsim.app/weapons/Laetum) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Larkspur](https://wfsim.app/weapons/Larkspur) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Lenz](https://wfsim.app/weapons/Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Lenz Prisma](https://wfsim.app/weapons/Prisma_Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Lex](https://wfsim.app/weapons/Lex) | Incarnon | Secondary | 30% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Lex Prime](https://wfsim.app/weapons/Lex_Prime) | Incarnon | Secondary | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Liturgia](https://wfsim.app/weapons/Evensong) | — | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [Marreta do Lobo](https://wfsim.app/weapons/Wolf_Sledge) | Throw | Melee | 51% / 3% / 46% | 33.3% / 33.3% / 33.3% |
| [Miter](https://wfsim.app/weapons/Miter) | Incarnon | Primary | 20% / 10% / 70% | 33.3% / 33.3% / 33.3% |
| [Morgha](https://wfsim.app/weapons/Morgha) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Morgha](https://wfsim.app/weapons/Morgha) | Base | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Multron](https://wfsim.app/weapons/Multron) | — | Companion | 0% / 100% / 0% | 33.3% / 33.3% / 33.3% |
| [Nataruk](https://wfsim.app/weapons/Nataruk) | — | Primary | 0% / 72% / 28% | 33.3% / 33.3% / 33.3% |
| [Nunchasa](https://wfsim.app/weapons/Nunchasa) | Alt-Fire | Primary | 0% / 25% / 25% | 33.3% / 33.3% / 33.3% |
| [Nunchasa](https://wfsim.app/weapons/Nunchasa) | Charged | Primary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [Orvius](https://wfsim.app/weapons/Orvius) | Throw | Melee | 20% / 5% / 75% | 33.3% / 33.3% / 33.3% |
| [Paracyst](https://wfsim.app/weapons/Paracyst) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Paris](https://wfsim.app/weapons/Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Paris](https://wfsim.app/weapons/Paris) | Incarnon | Primary | 20.6% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Paris Prime](https://wfsim.app/weapons/Paris_Prime) | Base | Primary | 2.5% / 80% / 17.5% | 33.3% / 33.3% / 33.3% |
| [Paris Prime](https://wfsim.app/weapons/Paris_Prime) | Incarnon | Primary | 19.2% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Paris-MK1](https://wfsim.app/weapons/MK1-Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Paris-MK1](https://wfsim.app/weapons/MK1-Paris) | Incarnon | Primary | 16.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Pathocista](https://wfsim.app/weapons/Pathocyst) | Throw | Melee | 17% / 14.9% / 27.1% | 33.3% / 33.3% / 33.3% |
| [Pathocista Coda](https://wfsim.app/weapons/Coda_Pathocyst) | Throw | Melee | 16.5% / 15.2% / 26.9% | 33.3% / 33.3% / 33.3% |
| [Pavor](https://wfsim.app/weapons/Dread) | Base | Primary | 5% / 5% / 90% | 33.3% / 33.3% / 33.3% |
| [Pavor](https://wfsim.app/weapons/Dread) | Incarnon | Primary | 25% / 0% / 25% | 33.3% / 33.3% / 33.3% |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Phenmor](https://wfsim.app/weapons/Phenmor) | Base | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [Plinx Tenet](https://wfsim.app/weapons/Tenet_Plinx) | Alt-Fire | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Quanta](https://wfsim.app/weapons/Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Quanta Mutalista](https://wfsim.app/weapons/Mutalist_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Quanta Mutalista](https://wfsim.app/weapons/Mutalist_Quanta) | Base | Primary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [Quanta Tenet](https://wfsim.app/weapons/Tenet_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Quanta Vandalizada](https://wfsim.app/weapons/Quanta_Vandal) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Quellor](https://wfsim.app/weapons/Quellor) | Alt-Fire | Primary | 42.9% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Rifle a Laser](https://wfsim.app/weapons/Laser_Rifle) | — | Companion | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Rifle a Laser Prime](https://wfsim.app/weapons/Prime_Laser_Rifle) | — | Companion | 10% / 70% / 20% | 33.3% / 33.3% / 33.3% |
| [Scourge](https://wfsim.app/weapons/Scourge) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Scourge Prime](https://wfsim.app/weapons/Scourge_Prime) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Scyotid](https://wfsim.app/weapons/Scyotid) | Semi-Auto | Secondary | 0% / 20% / 0% | 33.3% / 33.3% / 33.3% |
| [Seer Kuva](https://wfsim.app/weapons/Kuva_Seer) | — | Secondary | 20% / 52% / 28% | 33.3% / 33.3% / 33.3% |
| [Sepulcrum](https://wfsim.app/weapons/Sepulcrum) | Alt-Fire | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [Sepulcrum](https://wfsim.app/weapons/Sepulcrum) | Base | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [Simulor](https://wfsim.app/weapons/Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Simulor Synoid](https://wfsim.app/weapons/Synoid_Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Spira Prime](https://wfsim.app/weapons/Spira_Prime) | — | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Spirex Tenet](https://wfsim.app/weapons/Tenet_Spirex) | — | Secondary | 33.3% / 16.7% / 0% | 33.3% / 33.3% / 33.3% |
| [Sporelacer](https://wfsim.app/weapons/sporelacer_primary) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Sporelacer](https://wfsim.app/weapons/sporelacer_secondary) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Sporothrix](https://wfsim.app/weapons/Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [Sporothrix Coda](https://wfsim.app/weapons/Coda_Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [Stahlta](https://wfsim.app/weapons/Stahlta) | Base | Primary | 14% / 32% / 54% | 33.3% / 33.3% / 33.3% |
| [Stahlta](https://wfsim.app/weapons/Stahlta) | Charged | Primary | 20% / 30% / 50% | 33.3% / 33.3% / 33.3% |
| [Staticor](https://wfsim.app/weapons/Staticor) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Stinger](https://wfsim.app/weapons/Stinger) | — | Companion | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun](https://wfsim.app/weapons/Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun Prime](https://wfsim.app/weapons/Strun_Prime) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun Quimérica](https://wfsim.app/weapons/Strun_Wraith) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun-MK1](https://wfsim.app/weapons/MK1-Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Stug](https://wfsim.app/weapons/Stug) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Stug](https://wfsim.app/weapons/Stug) | Incarnon | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Supra](https://wfsim.app/weapons/Supra) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Supra Vandalizada](https://wfsim.app/weapons/Supra_Vandal) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Talons](https://wfsim.app/weapons/Talons) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tetra](https://wfsim.app/weapons/Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Tetra Prisma](https://wfsim.app/weapons/Prisma_Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Tetra Tenet](https://wfsim.app/weapons/Tenet_Tetra) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tetra Tenet](https://wfsim.app/weapons/Tenet_Tetra) | Base | Primary | 22% / 56% / 22% | 33.3% / 33.3% / 33.3% |
| [Tysis](https://wfsim.app/weapons/Tysis) | — | Secondary | 18.4% / 46.9% / 34.7% | 33.3% / 33.3% / 33.3% |
| [Tysis Coda](https://wfsim.app/weapons/Coda_Tysis) | — | Secondary | 23.7% / 42.1% / 34.2% | 33.3% / 33.3% / 33.3% |
| [Vectis](https://wfsim.app/weapons/Vectis) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Xoris](https://wfsim.app/weapons/Xoris) | Throw | Melee | 20% / 34% / 46% | 33.3% / 33.3% / 33.3% |
| [Zarr](https://wfsim.app/weapons/Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [Zarr](https://wfsim.app/weapons/Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Zarr Kuva](https://wfsim.app/weapons/Kuva_Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [Zarr Kuva](https://wfsim.app/weapons/Kuva_Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |

