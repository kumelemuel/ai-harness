# Adopción del harness craft-backend

<!--
Plantilla de la skill `craft-backend:adoption`: el documento vivo. Esta carpeta
se copia entera a `docs/` del proyecto (`docs/harness-adoption.md` y
`docs/harness-adoption/`), y se reemplaza todo lo que está entre `<…>`.
`slices/R1.md` es la forma del archivo de cada rebanada.
-->

> **Dónde está cada cosa.** Aquí, lo vivo: cabecera, filas abiertas del
> inventario (§2), dudas abiertas (§4), reglas (§5.1), el índice de las
> rebanadas pendientes (§5.3) con sus dependencias (§5.4) y sus cambios de
> contrato (§5.5), el cierre de los tests de arquitectura (§5.6), las
> decisiones (§5.7, una línea por decisión), los puntos de replanificación
> (§5.9) y las fricciones sin reportar (§6). En
> [`harness-adoption/archive.md`](harness-adoption/archive.md), lo cerrado: el
> resumen de la auditoría (§1), las filas resueltas o descartadas, §3, las dudas
> resueltas, las filas hechas de §5.5, el texto completo de las decisiones, los
> puntos de replanificación hechos, las sincronizaciones (§5.10), las fricciones
> corregidas y el método. En
> [`harness-adoption/costs.md`](harness-adoption/costs.md), el registro de
> rebanadas con su costo (§5.8). En `harness-adoption/slices/R<n>.md`, el
> detalle de cada rebanada pendiente; en `harness-adoption/archive/`, el de las
> hechas.
>
> **Qué lee cada sesión.** Una sesión de rebanada (`/craft-backend:adoption
> R<n>`) lee este documento entero y `harness-adoption/slices/R<n>.md`;
> `archive.md` y `costs.md`, solo si los necesita. Al cerrar la rebanada, en el
> mismo PR: sus filas cerradas pasan a `archive.md`, su archivo pasa a
> `harness-adoption/archive/` (`git mv`), su línea sale del índice de §5.3 y su
> fila de costo entra en `costs.md`.

Este archivo guarda el estado entre sesiones de la adopción de los principios
craft-backend (HEX, ERR, TDD, VER y los del stack) en este repositorio.

| Dato | Valor |
|---|---|
| Fecha de la auditoría | <AAAA-MM-DD> |
| Plugin | `craft-backend@ai-harness` <versión> |
| Commit auditado | `<sha>` (rama `<rama>`) |
| Revisor | `craft-backend:architecture-reviewer`, auditoría completa en solo lectura |
| Hallazgos | <N>: <a> de severidad alta, <m> media, <b> baja. Resumen por regla en [`archive.md`](harness-adoption/archive.md#1-resumen) |

## Cómo mantener este archivo

- **Lo cerrado sale de aquí en el mismo PR que lo cierra.** Un hallazgo
  resuelto cambia su **Estado** a `resuelto (<commit>)` (o `descartado` y el
  motivo) y su fila pasa a la tabla de su regla en `harness-adoption/archive.md`.
  Lo mismo con una duda resuelta, una fila hecha de §5.5, una fricción
  corregida y el detalle de una decisión. El archivo de la rebanada pasa de
  `slices/` a `archive/`. Este documento solo crece con lo vivo: si pasa de
  unas 300 líneas, algo cerrado quedó aquí.
- Los IDs de hallazgo (`HEX-1.3`, `ERR-4.2`…) son estables: no se renumeran. Un
  hallazgo nuevo recibe el siguiente número libre de su regla.
- Después de cada punto de replanificación (§5.9), volver a auditar con
  `architecture-reviewer` y actualizar la cabecera (fecha, commit, conteos).
- <Red de seguridad: dónde viven los tests de caracterización, si los hay.>

## Prioridades inmediatas

1. **<ID>:** <lo que no puede esperar a su rebanada, como un secreto versionado>.

Las ya resueltas pasan a `archive.md` («Cabecera y prioridades: lo resuelto»).

## 1. Resumen

En [`archive.md`](harness-adoption/archive.md#1-resumen): es la foto de la
auditoría inicial. Los conteos de hoy están en la cabecera.

## 2. Inventario

Solo las filas abiertas; las cerradas están en
[`archive.md`](harness-adoption/archive.md#2-inventario). Una tabla por skill.
**Corrección** dice cómo queda según el principio, no cómo llegar. Cada fila
cuenta como un hallazgo; si una misma violación se repite igual en varios
archivos, la fila lista todas las ubicaciones.

### HEX (hexagonal-architecture) y VER

| ID | Regla | archivo:línea | Violación | Sev. | Corrección | Estado |
|---|---|---|---|---|---|---|
| HEX-1.1 | HEX-1 Dependencias | <ruta:línea> | <qué viola> | alta | <cómo queda> | abierto |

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

En [`archive.md`](harness-adoption/archive.md#3-reglas-que-se-cumplen).

## 4. Dudas y hallazgos plausibles sin confirmar

No cuentan en el inventario. Si se confirman, pasan a él con el siguiente ID
libre de su regla; si se descartan, pasan a `archive.md`.

- **<Tema> (<ID de regla>).** <Qué se vio y qué falta para confirmarlo.>

## 5. Plan de rebanadas

Las rebanadas se citan como **R1…Rn**. Cada una es un PR que sale de `main`,
sin PRs apilados, y tiene que estar verde en CI. En ese mismo PR se actualiza el
inventario y lo cerrado pasa al archivo.

Datos verificados que condicionan el plan:
- `tools/architecture/baseline.txt` tiene <n> entradas. Coincide con la suma de §5.6.
- <Qué hacen y qué no hacen hoy los tests de arquitectura sobre este repo.>

### 5.1 Reglas transversales

- **Trinquete.** `baseline.txt` solo se achica, salvo en una sincronización con el
  harness (§5.10). Si un archivo que se mueve o
  renombra figura en la línea base, la violación se corrige en el lugar y la
  entrada se borra antes de mover. Antes de abrir cada PR: <comando de los
  tests de arquitectura del stack; en Rust, `cargo test -p architecture`>.
- **Red de seguridad.** <Qué tests no se modifican, salvo los cambios de
  contrato de §5.5.>
- **TDD.** Rojo primero también en un refactor de arquitectura: se borra o
  baja la entrada de la línea base, se confirma que el test falla con esa
  violación y se corrige hasta verde.
- <Verificación manual mientras haya algo que los tests no ven.>
- **Ritual de rebanada: convenciones del proyecto.** La skill las lee de aquí y
  mandan sobre sus valores por defecto. Si el proyecto tenía su propio comando
  de rebanada (`.claude/commands/…`), sus reglas se pasan aquí.
  - Commits: <convención e idioma; por ejemplo, Conventional Commits en inglés>.
  - PR: <siempre al terminar, o solo si el usuario lo pide (valor por defecto)>.
  - Limpieza: <qué se quita en la rebanada además de la línea base; por ejemplo,
    los `#[allow(…)]` del código que toca>.
  - <Otras: rama, etiquetas, revisores.>

### 5.2 <Decisión de orden: qué se corrige en el lugar y qué espera a la separación>

<Recomendación y por qué. Por defecto: corregir en el lugar antes de mover.>
Cuando ya se aplicó, pasa a `archive.md`.

### 5.3 Secuencia

Tamaños: XS (<50 líneas), S (<200), M (<500), L (>500 o muchos archivos).

Una línea por rebanada pendiente, en el orden del plan. El detalle (alcance,
IDs, línea base, rojos, riesgos, contrato, tamaño y resultado) está en
`harness-adoption/slices/R<n>.md`. *Lista* quiere decir que
sus dependencias ya están hechas. Las hechas están en
`harness-adoption/archive/`.

Si el plan tiene fases, un encabezado `#### Fase <n>: <nombre>` antes de las
filas de cada una.

| Rebanada | Estado | Depende de | Detalle |
|---|---|---|---|
| R1. <Título> | <lista \| pendiente> | <rebanadas> | [`R1.md`](harness-adoption/slices/R1.md) |

> **Punto de replanificación P<n> (después de R<n>).** Ver §5.9.

### 5.4 Dependencias y paralelismo

```
R1 ─┬─ R2
    └─ R3 ─ …
```

### 5.5 Cambios del contrato externo (todos explícitos)

Solo las filas pendientes; las hechas, en `archive.md`. Si el cambio pasa por un
helper de caracterización compartido entre contextos, la fila lo nombra (skill
`adoption`, «Un cambio de contrato en un helper compartido»).

| Rebanada | Cambio | Tests de caracterización que cambian |
|---|---|---|

### 5.6 Cierre de cada test de arquitectura

Solo los tests con entradas abiertas; los que quedaron en cero y la historia,
en `archive.md`.

| Test | Entradas hoy | Queda en cero en |
|---|---|---|

Los hallazgos que no son de código no tienen rebanada: <IDs y por qué>.

### 5.7 Decisiones del usuario

Una línea por decisión, con la rebanada que la aplica. El planteo y el texto
completo, en `archive.md`.

- **D<n>** (<rebanadas>, <fecha>): <qué se decidió>.

Abiertas:
- **D<n>. <Tema> (<rebanadas>).** <Opciones a, b, c y cuál propone el plan.>

### 5.8 Registro de rebanadas

En [`harness-adoption/costs.md`](harness-adoption/costs.md).

### 5.9 Puntos de replanificación

En cada uno, antes de abrir la rebanada siguiente:

1. Auditoría completa con `architecture-reviewer` y actualización de la cabecera.
2. Los tests de arquitectura del stack, y comparar las entradas de `baseline.txt` con
   §5.6 menos lo ya cerrado. Si no coinciden, explicar la diferencia.
3. Revisar las decisiones abiertas de §5.7 que bloquean lo que sigue.
4. Comparar tamaño y costo reales de `costs.md` con lo estimado, y partir lo
   que viene si algo quedó más grande de lo previsto.
5. Reescribir aquí lo que cambie del plan, en un PR de solo documentación. El
   detalle del punto hecho va a `archive.md`.

### 5.10 Sincronizaciones con el harness

Una por PR propio, sin cambios de código (`/craft-backend:adoption sincronizar
<tag>`). El análisis completo de `compare_baseline.py` va en el PR; la fila
resumen de cada una, en `archive.md`.

## 6. Fricciones con el harness

Lo que el harness no cubrió o cubrió mal durante la adopción. Cada fricción se
reporta al harness. Al resolverse, se anota la versión que la cierra y la fila
pasa a `archive.md`.

| Fecha | Rebanada | Fricción | Efecto en la adopción | Estado en el harness |
|---|---|---|---|---|
