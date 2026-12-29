# Cómo juzga WFSim una configuración

Cómo evalúa WFSim una configuración de Warframe. Cada regla explica qué hace la calculadora, por qué lo hace y en qué mediciones se basa.

## Cada puntuación depende del criterio de evaluación

**Cada configuración se evalúa en un combate con nombre propio que define el objetivo, su nivel, la duración del combate y qué se mide. Solo se pueden comparar puntuaciones obtenidas con el mismo criterio de evaluación.**

### Por qué

- El valor de un impacto depende de la armadura, la sobreguardia, la facción y las debilidades elementales del objetivo, así como del número de enemigos al alcance. Sin los datos del combate, es imposible reproducir o comparar el resultado.
- Cada criterio de evaluación detalla todas las condiciones para que cualquiera pueda repetir el combate y obtener la misma puntuación.
- La configuración óptima puede cambiar de un criterio a otro porque cada combate pone a prueba aspectos distintos.

### Cómo aplicarlo

- Antes de comparar dos configuraciones, verifica que ambas hayan sido puntuadas bajo el mismo criterio de evaluación; bajo criterios distintos, no compares los números.
- Cita una puntuación junto con el nombre de su criterio de evaluación.

### Mediciones de referencia

- En el juego · El mismo impacto de Vacío causa 14 de daño en el cuerpo de un Centurión Thrax y 9 en el de otra unidad. [M98-void-weakness-overguard-and-thrax-body](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M98-void-weakness-overguard-and-thrax-body.md)

### Los criterios de evaluación

- **Objetivo único estándar · Centurión Thrax Nv. 9999 del Camino de Acero · 100% al punto débil · Condiciones estándar · 180 s · KPM**: Estándar significa un conjunto de condiciones para cada configuración: un objetivo resistente y sin alianza, la misma pelea y las mismas reglas, para que un número se reproduzca en cualquier máquina y dos configuraciones se comparen directamente. Tus condiciones propias se establecen en el simulador.
- **Multitud estándar · Semianillo de 100 a 3 m · Centurión Thrax Nv. 200 del Camino de Acero · 0% al punto débil · Desde la cadera · Retroceso realista · Condiciones estándar · 180 s · KPM**: Multitud estándar mide el alcance de limpieza de sala y el manejo en el extremo opuesto a Objetivo único estándar: cien Centuriones Thrax de nivel 200 del Camino de Acero dispuestos en un semianillo frontal de 180 grados por ángulo áureo con una separación media de 3 m, disparando desde la cadera al centro del cuerpo con recuperación realista del retroceso y 5 segundos de reaparición por enemigo.
- **Varios objetivos estándar · 5×5 a 3 m · Centurión Thrax Nv. 9999 del Camino de Acero · 100% al punto débil · Condiciones estándar · 180 s · KPM**: Estándar significa un conjunto de condiciones para cada configuración: una multitud de objetivos resistentes y sin alianza, apretados lo más posible mientras cada área de efecto elemental aún alcanza, sin ser más grande de lo necesario para contenerlos enteros, la misma pelea y las mismas reglas, para que un número se reproduzca en cualquier máquina y dos configuraciones se comparen directamente. Tus condiciones propias se establecen en el simulador.
- **Demoledor · un objetivo · Devorador Demoledor Nv. 9999 del Camino de Acero · 100% al punto débil · Condiciones estándar · salud para 4 jugadores · 180 s · KPM**: Una pelea específica que los jugadores ejecutan, medida tal como es en lugar de como sustituto de la mayoría del juego: un Devorador Demoledor que una unidad completa enfrenta, desmantelado por un arma.
- **Artillero Pesado · un objetivo · Artillero Pesado Corrupto Eximus Nv. 9999 del Camino de Acero · 100% al punto débil · Condiciones estándar · 180 s · KPM**: Una pelea específica que los jugadores ejecutan, medida tal como es en lugar de como sustituto de la mayoría del juego: el Artillero Pesado Corrupto Eximus de las Fisuras del Vacío, desmantelado por un arma.

https://wfsim.app/benchmark

## Se simula el combate paso a paso

**Las acumulaciones, mejoras, efectos de estado, sobreguardia y armadura parten de los valores iniciales del juego y cambian con cada impacto. Que una carta indique un máximo no implica que se empiece con ese valor.**

### Por qué

- La utilidad de una mejora que se acumula al matar depende de las bajas que permita el combate. Si solo puedes eliminar dos objetivos por minuto, rara vez se activa. Si eliminas uno por segundo, se mantiene casi todo el tiempo.
- Cada impacto tiene en cuenta lo que dejaron los anteriores, como un estado ya aplicado, la armadura eliminada o una acumulación a punto de detonar.
- Solo se empieza con el máximo de acumulaciones si la mejora no tiene límite de tiempo ni se consume, ya que cualquiera puede mantenerla durante todo el combate.

### Cómo aplicarlo

- Contra un objetivo resistente, comprueba con qué frecuencia se activa una mejora temporal o por baja antes de contar con el máximo de acumulaciones.
- Una configuración que lidera contra objetivos débiles puede quedar rezagada contra objetivos duros, y viceversa.

### Mediciones de referencia

- En el motor · Una configuración obtuvo un 60% menos contra un objetivo de Camino de Acero nivel 9999 cuando sus mejoras con temporizador comenzaron en cero y debían ganarse, y un 0,9% menos en nivel 30. [M27-buff-seed](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M27-buff-seed.md)

## Bajas por minuto, no daño por segundo

**Se cuentan las bajas por minuto, incluida la fracción del objetivo actual que ya se ha eliminado. No suma el daño a enemigos muertos ni los efectos que ya alcanzaron su límite de acumulaciones.**

### Por qué

- El daño por segundo incluye todas las cifras de daño que produce el arma, incluso contra enemigos ya muertos. Las bajas por minuto solo cuentan lo que contribuye a eliminar objetivos.
- El multidisparo añade impactos a cada bala del arma. Cada uno tiene su propia cifra de daño y sus propias tiradas de crítico y de estado, pero alcanza el mismo punto que la bala.
- Al contar también la fracción eliminada del objetivo, una configuración puede entrar en la clasificación aunque no consiga ninguna baja completa.

### Cómo aplicarlo

- Evalúa la configuración por las bajas por minuto que consigue con el criterio elegido, no por el daño por segundo.
- No cuentes el multidisparo como balas adicionales que alcanzan otros objetivos.

### Mediciones de referencia

- En el juego · Si disparas una ráfaga de tres balas a un enemigo que muere con la primera, ninguna de las balas restantes alcanza al enemigo de detrás. [M119-multishot-rides-the-round](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M119-multishot-rides-the-round.md)
- En el juego · Si un disparo eleva a diez las acumulaciones de explosión, se produce una sola detonación y se pierden los demás efectos de explosión de ese disparo. [M108-blast-pile-drops-the-rest-of-its-shot](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M108-blast-pile-drops-the-rest-of-its-shot.md)

## El juego es la autoridad.

**Si una medición en el juego contradice la wiki de Warframe, WFSim da prioridad a la medición.**

### Por qué

- La Wiki de Warframe proporciona una referencia para los mecanismos del juego. Las pruebas en el juego pueden mostrar cómo se combinan los efectos y qué significa un número especificado.
- Los registros a continuación ofrecen ejemplos de pruebas en el juego que puedes repetir.
- Un valor probado cambia solo con una nueva lectura en el juego.

### Cómo aplicarlo

- Cuando la redacción de una carta y una lectura en el juego no coinciden, sigue la lectura.
- Si tus mediciones en el juego difieren de los resultados de WFSim, confía en tus mediciones.

### Mediciones de referencia

- En el juego · Al añadir una bonificación del +30% a otra del +50% por disparo a la cabeza, el daño medido es 1.1998 veces el inicial. Las bonificaciones se suman (1.2) en lugar de multiplicarse (1.3). [M60-headshot-bonuses-add](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M60-headshot-bonuses-add.md)
- En el juego · Se observó que el lanzamiento de Scourge activaba una recarga cada vez, por lo que su ciclo incluye tanto el tiempo de preparación como la recarga. [M43-throw-cycle-includes-reload](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M43-throw-cycle-includes-reload.md)

## Una puntuación se calcula, nunca se escribe a mano.

**Una configuración en la clasificación es cualquiera que alguien envió o una búsqueda encontró, y su puntuación es la del motor: la prueba de referencia se ejecuta muchas veces bajo una semilla fija.**

### Por qué

- La probabilidad decide gran parte de lo que hace una configuración, por lo que una sola prueba no puede clasificarla: una sola ejecución puede poner un signo negativo delante de un mod de estado de +30%.
- Una semilla fija permite a cualquiera que tenga el código fuente reproducir cada puntuación.
- Una entrega es una configuración, nunca un número, por lo que ninguna puntuación en la clasificación fue escrita a mano.

### Cómo aplicarlo

- No clasifiques las configuraciones a partir de una sola prueba.
- Enlaza a una fila de la clasificación en lugar de repetirla: el enlace abre la configuración en la calculadora, donde se puede ejecutar de nuevo.

### Mediciones de referencia

- En el motor · Con una prueba por candidato, la mejora de un mod de estado fue del +30% con un margen de ±39 puntos. Incluso con cuatrocientas pruebas, el margen seguía siendo de ±5.6 puntos. [M24-one-run-gain-cannot-rank](https://github.com/magenie33/wfsim/blob/main/docs/measurements/M24-one-run-gain-cannot-rank.md)

## Primero el arma, sin agrietado.

**La clasificación muestra primero la mejor configuración sin agrietado. Cada agrietado se evalúa por la combinación de atributos positivos y negativos, con los mejores valores posibles, y se compara con la configuración líder sin agrietado.**

### Por qué

- Los atributos de cada agrietado se obtienen al azar. Clasificar las cartas individuales premiaría la suerte. En cambio, cualquiera puede intentar conseguir una combinación de atributos concreta.
- Todas las configuraciones se evalúan con la inversión máxima de Formas, todas las cartas al rango máximo y la máxima bonificación de valencia. Se evalúan las decisiones de cada jugador, no cuánto tiempo ha dedicado a conseguir recursos.

### Cómo aplicarlo

- Cita la fila sin agrietado para indicar el rendimiento del arma y la fila con agrietado para mostrar cuánto aporta esa combinación.
- Compara agrietados por su mejora sobre el líder sin agrietado del mismo criterio y modo.

### Lectura adicional

- [BOARD.md](https://github.com/magenie33/wfsim/blob/main/docs/BOARD.md): Cómo guarda y evalúa la clasificación las combinaciones de atributos de los agrietados

## Lo que no se modela se dice

**Un arma, un mod, un arcano, una evolución y un enemigo indican cada uno lo que el motor no modela de ellos, y una puntuación solo se mantiene dentro de lo modelado.**

### Por qué

- Un número con un hueco que nadie ha indicado se lee como completo. Un hueco indicado dice dónde verificarlo tú mismo en el juego.

### Cómo aplicarlo

- Lleva las notas de un arma sobre lo que no se modela junto con su puntuación.
- Cuando un hueco afecta a la pregunta, indícalo en lugar de estimar alrededor de él.

### Lectura adicional

- [UNMODELLED.md](https://github.com/magenie33/wfsim/blob/main/docs/UNMODELLED.md): Cada mecánica que el motor no modela, en un solo registro.

