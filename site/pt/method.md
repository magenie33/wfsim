# Como o WFSim avalia uma build

Como o WFSim avalia uma build de Warframe. Cada regra explica o que a calculadora faz, por quê e em quais medições se baseia.

## Cada pontuação depende do critério de avaliação

**Cada build é avaliada em um combate específico. Ele define o alvo, o nível, a duração e o que entra na pontuação. Só é possível comparar pontuações obtidas pelo mesmo critério.**

### Por quê

- O efeito de um acerto depende do alvo. Armadura, Guarda Reforçada, facção, fraquezas elementais e quantidade de inimigos ao alcance fazem diferença. Sem conhecer as condições do combate, não dá para reproduzir nem comparar o resultado.
- O critério de avaliação especifica todas as condições para que qualquer pessoa possa repetir o combate e obter a mesma pontuação.
- A melhor build pode mudar conforme o critério, pois cada combate avalia aspectos diferentes.

### Como aplicar

- Antes de comparar duas builds, verifique se ambas foram avaliadas pelo mesmo critério. Se os critérios forem diferentes, as pontuações não são comparáveis.
- Ao citar uma pontuação, inclua o nome do critério de avaliação.

### Medições de referência

- No jogo · A mesma instância de Dano de Void causa 14 de dano no corpo de um Centurião Thrax e 9 no de outra unidade. [M98-void-weakness-overguard-and-thrax-body](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M98-void-weakness-overguard-and-thrax-body.md)

### Critérios de avaliação

- **Alvo único padrão · Centurião Thrax Nv. 9999 SP · Mira em pontos fracos: 100% · Condições padrão · 180 s · KPM**: Padrão significa um conjunto de condições para cada build: um alvo difícil e não aliado, o mesmo combate e as mesmas regras, então um número se reproduz em qualquer máquina e duas builds podem ser comparadas diretamente. Suas próprias condições são definidas no simulador.
- **Multidão padrão · Meio-anel de 100 a 3 m · Centurião Thrax Nv. 200 SP · Mira em pontos fracos: 0% · Tiro livre · Recuo realista · Condições padrão · 180 s · KPM**: Multidão Padrão mede alcance de limpeza de sala e manuseio no extremo oposto ao Alvo Único Padrão: cem Centuriões Thrax nível 200 no Percurso de Aço dispostos em um meio-anel frontal de 180 graus por ângulo áureo com espaçamento médio de 3 m, em tiro livre no centro do corpo com recuperação realista do recuo e 5 segundos de ressurgimento por alvo.
- **Múltiplos alvos padrão · 5×5 a cada 3 m · Centurião Thrax Nv. 9999 SP · Mira em pontos fracos: 100% · Condições padrão · 180 s · KPM**: O padrão significa um conjunto de condições para cada build: uma multidão de alvos difíceis e sem aliança, empilhados o mais perto possível, com cada área de efeito elemental ainda alcançando, e sem maior que o espaço que os contém inteiros, o mesmo combate e as mesmas regras, então um número se reproduz em qualquer dispositivo e duas builds se comparam diretamente. Suas próprias condições são definidas no simulador.
- **Demolidor · 1 alvo · Devorador Demolidor Nv. 9999 SP · Mira em pontos fracos: 100% · Condições padrão · Vida para 4 jogadores · 180 s · KPM**: Este teste reproduz um combate específico do jogo em que uma única arma enfrenta um Demolidor ajustado para um esquadrão completo. O resultado vale para essa situação.
- **Fuzileira Pesada · 1 alvo · Fuzileira Pesada Corrompida Eximus Nv. 9999 SP · Mira em pontos fracos: 100% · Condições padrão · 180 s · KPM**: Este teste reproduz um combate específico do jogo em que uma única arma enfrenta a Fuzileira Pesada Corrompida Eximus das Fissuras do Void. O resultado vale para essa situação.

https://wfsim.app/benchmark

## O combate é simulado golpe a golpe

**Acúmulos, bônus, efeitos de Status, Guarda Reforçada e Armadura começam com os mesmos valores do jogo e mudam a cada acerto. A existência de um limite na carta não significa que o efeito comece no máximo.**

### Por quê

- O valor de um bônus cumulativo por abate depende da frequência dos abates. Contra um alvo que morre duas vezes por minuto, o bônus raramente se acumula. Contra um que morre a cada segundo, ele fica ativo quase o tempo todo.
- Cada golpe considera o que os anteriores deixaram no alvo, como efeitos de Status ativos, Armadura já removida ou acúmulos prestes a explodir.
- Somente bônus sem limite de tempo e que não se consomem começam no máximo, pois qualquer jogador pode mantê-los durante todo o combate.

### Como aplicar

- Contra alvos resistentes, verifique com que frequência a build consegue ativar bônus temporários ou por abate antes de contar com o máximo de acúmulos.
- Uma build que lidera contra alvos fracos pode ficar para trás contra alvos resistentes, e vice-versa.

### Medições de referência

- No simulador · Ao começar sem bônus temporários e ter que ativá-los durante o combate, uma build perdeu 60% da pontuação contra um alvo de nível 9999 no Percurso de Aço e 0,9% contra um de nível 30. [M27-buff-seed](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M27-buff-seed.md)

## Abates por minuto como medida de desempenho

**O critério de avaliação conta abates por minuto e inclui a fração já eliminada do alvo atual. Dano a um alvo morto e efeitos que já atingiram o limite de acúmulos não somam pontos.**

### Por quê

- O dano por segundo inclui todo o dano causado pela arma, até mesmo contra alvos já mortos. Os abates por minuto contam apenas o que contribui para eliminar os alvos.
- O Tiro Múltiplo acrescenta instâncias de dano a cada projétil da arma. Cada uma tem dano, crítico e Status próprios e atinge o mesmo local que o projétil.
- Ao contar a fração já eliminada do alvo, até uma build que não consegue concluir um abate pode entrar no ranking.

### Como aplicar

- Para avaliar uma build, use os abates por minuto no cenário escolhido em vez do dano por segundo.
- Não conte o Tiro Múltiplo como disparos extras que atingem outros alvos.

### Medições de referência

- No jogo · Se o primeiro disparo de uma rajada de três matar o alvo, nenhum dos disparos da rajada atingirá o inimigo atrás dele. [M119-multishot-rides-the-round](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M119-multishot-rides-the-round.md)
- No jogo · Ao atingir dez acúmulos de Explosivo com um disparo, ocorre uma única detonação. Os demais efeitos de Explosivo desse disparo são perdidos. [M108-blast-pile-drops-the-rest-of-its-shot](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M108-blast-pile-drops-the-rest-of-its-shot.md)

## O jogo é a referência final

**Quando uma medição in-game e a Wiki de Warframe discordarem, o WFSim segue a medição in-game.**

### Por quê

- A Wiki de Warframe fornece referência sobre mecânicas do jogo. Testes in-game podem mostrar como efeitos se combinam e o que um número listado significa.
- Os registros abaixo mostram exemplos de testes in-game que você pode repetir.
- Um valor testado muda apenas com uma nova leitura no jogo.

### Como aplicar

- Quando a redação de um cartão e uma leitura in-game discordarem, siga a leitura.
- Quando sua própria leitura in-game discordar do WFSim, confie na sua leitura.

### Medições de referência

- No jogo · Com dois bônus de tiro na cabeça de +50% e +30%, o dano medido no jogo é 1,1998 vez o dano com apenas o primeiro bônus. O resultado confirma a soma (1,2), em vez da multiplicação (1,3). [M60-headshot-bonuses-add](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M60-headshot-bonuses-add.md)
- No jogo · Nos testes, cada arremesso da Scourge iniciou uma recarga. Por isso, o ciclo inclui os tempos de preparação e de recarga. [M43-throw-cycle-includes-reload](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M43-throw-cycle-includes-reload.md)

## A pontuação é calculada automaticamente

**O ranking reúne builds enviadas pelos jogadores ou encontradas em buscas. Para calcular a pontuação, o simulador repete o combate do critério escolhido várias vezes com uma semente fixa.**

### Por quê

- O acaso afeta tanto o desempenho de uma build que uma única tentativa pode fazer um Mod de Status que rende +30% parecer prejudicial.
- Com uma semente fixa, qualquer pessoa com o código-fonte pode reproduzir a pontuação.
- O jogador envia a build. Todas as pontuações no ranking são calculadas automaticamente.

### Como aplicar

- Evite classificar builds com base em uma única tentativa.
- Compartilhe o link da linha do ranking. Ele abre a build na calculadora para que qualquer pessoa possa repetir a simulação.

### Medições de referência

- No simulador · Com uma execução por candidato, um Mod de Status rendeu +30%, com margem de erro de 39 pontos percentuais para mais ou para menos. Mesmo com quatrocentas execuções, a margem ainda era de 5,6 pontos. [M24-one-run-gain-cannot-rank](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M24-one-run-gain-cannot-rank.md)

## Arma primeiro, sem Riven

**O ranking mostra primeiro a melhor build sem Riven. Cada combinação de atributos de um Riven, incluindo o atributo negativo, é avaliada com os melhores valores possíveis e comparada à líder sem Riven.**

### Por quê

- Cada Riven pertence a um jogador e tem atributos aleatórios. Classificar itens individuais seria medir a sorte. Qualquer jogador pode tentar obter a mesma combinação.
- Toda build recebe o investimento máximo em Formas, cartas no nível máximo e bônus de Valência no limite. Assim, o ranking avalia as escolhas de configuração independentemente do tempo gasto coletando recursos.

### Como aplicar

- Use a linha sem Riven como referência de desempenho da arma e a linha com Riven para mostrar o ganho dessa combinação.
- Compare os Rivens pelo ganho em relação à melhor build sem Riven no mesmo modo e pelo mesmo critério.

### Leitura adicional

- [BOARD.md](https://github.com/magenie33/wfsim/blob/main/docs/BOARD.md): Como o ranking registra e classifica uma combinação de atributos de Riven.

## Limitações da simulação

**Cada arma, Mod, Arcano, evolução e inimigo indica o que o simulador não reproduz. A pontuação só é válida para os efeitos simulados.**

### Por quê

- Um resultado pode parecer completo se as limitações forem omitidas. Conhecê-las ajuda a decidir o que conferir no jogo.

### Como aplicar

- Ao compartilhar a pontuação de uma arma, inclua as observações sobre o que não foi simulado.
- Se uma limitação afetar a resposta, explique o motivo em vez de tentar compensá-la com uma estimativa.

### Leitura adicional

- [UNMODELLED.md](https://github.com/magenie33/wfsim/blob/main/docs/UNMODELLED.md): Lista de todas as mecânicas que o simulador não reproduz.

