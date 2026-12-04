# ADR <NNNN>: <decisión en una frase>

<!--
Plantilla de ADR de craft-backend. Se copia a `docs/adr/<NNNN>-<slug>.md` del
proyecto (numeración correlativa, nunca reutilizada) y se reemplaza todo lo
que está entre `<…>`. Las secciones marcadas "si aplica" se borran enteras
cuando no aplican; las demás son obligatorias.

Un ADR aceptado no se reescribe: si la decisión cambia, se escribe uno nuevo
que lo reemplaza, y en este solo se actualizan "Estado" y "Reemplazado por".

Una skill puede exigir subsecciones propias dentro de "Contexto" (por ejemplo,
`persistence-decision` pide la forma de cada agregado). Los campos de la tabla
de cabecera se leen por herramientas: no cambies sus nombres.
-->

| Campo | Valor |
|---|---|
| Estado | <Propuesto · Aceptado · Reemplazado> |
| Fecha | <AAAA-MM-DD> |
| Tema | <persistencia · integración · …> |
| Contextos | <`ctx`, uno o varios, en backticks y separados por coma> |
| Reemplaza | <ADR NNNN, o "ninguno"> |
| Reemplazado por | <ADR NNNN, o "ninguno"> |

## Contexto

<Qué problema obliga a decidir ahora, y las fuerzas en juego: requisitos del
dominio, restricciones técnicas, del equipo y del presupuesto. Hechos y
supuestos por separado: un supuesto se escribe como tal ("suponemos ≤ 10 000
comunidades el primer año") para que un disparador pueda desmentirlo.>

### Objetivos que no vienen del dominio (si aplica)

<Aprendizaje, caso de estudio, preparación para un crecimiento previsto, una
exigencia del cliente. Cada uno con nombre propio, para que no se confunda con
una necesidad del dominio, y con al menos un disparador de reevaluación
abajo.>

## Decisión

<Lo que se decidió, en presente y en una o dos frases ("`communities` persiste
en PostgreSQL"), y después el detalle que hace falta para aplicarlo.>

## Alternativas consideradas

| Alternativa | A favor | En contra | Por qué no |
|---|---|---|---|
| <opción> | <…> | <…> | <la razón decisiva, una línea> |

<Al menos una alternativa además de la elegida. "No hacer nada" o "dejarlo
como está" cuenta si era viable.>

## Tensiones (si aplica)

<Fuerzas que tiran en direcciones distintas y que la decisión no resuelve del
todo: se nombran aquí en vez de resolverse en silencio. Cada una con lo que se
acepta perder y cuál disparador la vigila.>

## Consecuencias

- **Lo que se gana:** <…>
- **Lo que cuesta:** <trabajo, operación, dependencias nuevas, tiempo de CI>.
- **Lo que queda obligado:** <reglas que el código tiene que seguir desde
  ahora, y cómo se verifican: test, revisor o nada>.

## Disparadores de reevaluación

Señales observables que obligan a revisar esta decisión. Cada una dice dónde
se mira y qué valor la activa; "si el sistema crece" no es un disparador.

| Señal | Dónde se observa | Umbral | Qué se revisa |
|---|---|---|---|
| <latencia p95 de la consulta X> | <métrica, log, test> | <> 200 ms durante una semana> | <el índice, o la base del contexto> |

<Cada supuesto del Contexto y cada objetivo que no viene del dominio tiene al
menos una fila.>
