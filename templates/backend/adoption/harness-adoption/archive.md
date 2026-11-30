# Adopción del harness craft-backend: archivo

<!--
Plantilla de la skill `craft-backend:adoption`. Va a
`docs/harness-adoption/archive.md`. Las sesiones de rebanada no lo leen entero:
solo agregan, en el mismo PR que cierra algo, lo que sale del documento vivo.
-->

Lo cerrado de [`../harness-adoption.md`](../harness-adoption.md), movido sin
cambios. Los números de sección son los del documento vivo. Los costos están en
[`costs.md`](costs.md); el detalle de las rebanadas hechas, en `archive/`.

## Cabecera y prioridades: lo resuelto

- **<ID>:** <qué se resolvió> (<commit o PR>).

## 1. Resumen

Foto de la auditoría inicial. Los conteos de hoy están en la cabecera del
documento vivo.

| Regla | Alta | Media | Baja | Total |
|---|---|---|---|---|
| HEX-1 Dependencias hacia adentro | | | | |
| <una fila por regla con hallazgos> | | | | |
| **Total** | | | | |

## 2. Inventario

Filas resueltas o descartadas, con su estado (`resuelto (<commit>)` o
`descartado` y el motivo). Una tabla por skill, como en el documento vivo.

### HEX (hexagonal-architecture) y VER

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|

### ERR (error-handling)

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|

### TDD (tdd)

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|

### <Stack> (<skill del stack>)

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|

## 3. Reglas que se cumplen

Sin ninguna violación en la auditoría inicial:
- **<ID>:** <por qué se cumple>.

Partes que sí se cumplen dentro de reglas que tienen hallazgos:
- **<ID> (<aspecto>):** <qué se cumple>.

## 4. Dudas resueltas

- **<Tema> (<ID de regla>).** <Cómo se resolvió: confirmada como <ID> o descartada, y por qué.>

## 5. Plan de rebanadas

### 5.5 Cambios del contrato externo: filas hechas

| Rebanada | Cambio | Tests de caracterización que cambiaron |
|---|---|---|

### 5.6 Cierre de cada test de arquitectura: historia

| Test | Entradas al empezar | Quedó en cero en |
|---|---|---|

### 5.7 Decisiones del usuario: texto completo

- **D<n>. <Tema> (<rebanadas>, <fecha>).** <Qué se decidió.>
  - *Planteo:* <opciones y por qué se eligió esta>.

### 5.9 Puntos de replanificación hechos

**P<n> (<fecha>, sobre `<sha>`).** <Lo que salió de cada paso de §5.9.>

### 5.10 Sincronizaciones con el harness

| Fecha | Tag | PR | Entradas antes → después | Se mantienen | Cambian de clave | Nuevas (IDs) |
|---|---|---|---|---|---|---|

## 6. Fricciones corregidas

| Fecha | Rebanada | Fricción | Efecto en la adopción | Versión que la corrige |
|---|---|---|---|---|

## Método

- <Qué se leyó y cómo se verificó cada `archivo:línea`.>
- <Qué se ejecutó y qué no.>
