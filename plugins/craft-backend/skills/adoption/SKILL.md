---
name: adoption
description: Ritual de adopción de craft-backend en un backend existente (auditoría, documento de estado, línea base, rebanadas y sincronización con versiones nuevas del harness). Se invoca a mano con /craft-backend:adoption.
argument-hint: "[empezar | R<n> | replanificar | sincronizar <tag>]"
disable-model-invocation: true
---

# Adopción de craft-backend

Se usa junto con `hexagonal-architecture`, `error-handling`, `tdd` y la skill
del stack (en Rust, `rust-stack`). **Cárgalas antes de tocar código.**

- `references/adoption/`: plantilla del documento de estado, que se copia
  entera a `docs/` del proyecto. Son cuatro piezas:
  - `harness-adoption.md`: el documento vivo, con lo abierto (inventario,
    reglas, índice de rebanadas, decisiones, fricciones);
  - `harness-adoption/archive.md`: lo cerrado;
  - `harness-adoption/costs.md`: el registro de costos;
  - `harness-adoption/slices/R<n>.md`: una por rebanada pendiente. Al cerrarla,
    pasa a `harness-adoption/archive/`.

  Una sesión lee el documento vivo y el archivo de su rebanada, nunca el
  `archive.md` entero: así la lectura no crece con la adopción. **Lo cerrado sale
  del documento vivo en el mismo PR que lo cierra.** Si el proyecto tiene un
  documento único de una versión anterior, pártelo así en un PR de solo
  documentación antes de la rebanada siguiente.
- En Rust, el README del stack (`rust-stack`, `references/rust.md`, sección
  "Migración incremental") explica el trinquete y el modo legacy de
  `tools/architecture`.

## 1. Empezar (una vez)

1. Auditoría completa con `craft-backend:architecture-reviewer`, en solo
   lectura. Dile en el encargo que el alcance es el repo entero, no un diff. Copia la plantilla (`references/adoption/` a `docs/`) y llena §2 y §4 del documento vivo, y §1 y §3 en `archive.md`: un ID estable por hallazgo
   (`HEX-1.3`), con `archivo:línea` verificado.
2. **Red de seguridad.** Identifica los tests que fijan el contrato externo
   (HTTP u otro). Si no hay, la primera rebanada los escribe, antes de
   cualquier refactor: TDD-1 solo cubre un refactor con tests en verde que
   fijen el comportamiento. Anótalos en el documento (cabecera y §5.1).
3. Agrega `tools/architecture` desde la plantilla del stack. En Rust, con el
   modo legacy si hay un crate por contexto o un `shared/` como kernel.
4. Llena la línea base con lo que los tests de arquitectura reportan hoy. Es la
   única vez que se llena, salvo una sincronización con el harness (sección 4
   de esta skill). El hook bloquea las ediciones que la agrandan: el usuario
   abre esa sesión con la variable ya exportada (`CRAFT_BACKEND_BASELINE_INIT=1
   claude`) y la cierra al terminar. El hook la lee del entorno con que arrancó
   Claude Code: exportarla a mitad de sesión no sirve. **Antes de vaciar o tocar
   la línea base**, corre `echo $CRAFT_BACKEND_BASELINE_INIT`; si no da `1`,
   detente y pide al usuario que reabra con `CRAFT_BACKEND_BASELINE_INIT=1 claude
   --continue`. Las entradas salen de los tests, no a mano: en Rust,
   `ARCH_BASELINE_PRINT=1 cargo test -p architecture --no-fail-fast --
   --nocapture 2>&1 | grep -o 'baseline: .*' | sed 's/^baseline: //' | sort >
   /tmp/baseline-entries.txt`, con `--no-fail-fast` (sin él, el informe se
   corta en el primer binario que falla). Agrégalas a `baseline.txt` con Write,
   nunca por shell (`>>`): el hook tiene que verlas. Cada entrada se concilia
   con un hallazgo del inventario.
5. Llena "Ritual de rebanada" en §5.1 con las convenciones del proyecto: lo que
   digan su `CLAUDE.md`, `AGENTS.md`, `CONTRIBUTING.md` o un comando de rebanada
   propio (`.claude/commands/`). Lo que no esté, pregúntalo.
6. Escribe el plan (§5): rebanadas chicas, orden por dependencias, puntos de
   replanificación, y qué decisiones son del usuario (§5.7). Una línea por
   rebanada en el índice de §5.3 y su detalle en `slices/R<n>.md`. Por defecto,
   **corregir en el lugar antes de mover**: el trinquete no sigue los
   movimientos.

## 2. Una rebanada (`R<n>` en los argumentos)

### Antes de empezar
1. `git switch main && git pull`. **Cada rebanada sale de `main`; nunca de la
   rama de otra rebanada.** No se apilan PRs.
2. Lee `docs/harness-adoption.md` entero y
   `docs/harness-adoption/slices/R<n>.md`. `archive.md` y `costs.md`, solo la
   sección que necesites. Confirma que las dependencias de la rebanada (§5.3)
   están hechas y su código está en `main`. Si no, detente y avisa.
3. Si `costs.md` tiene filas en `Tokens: pendiente`, pídele al usuario el
   `/cost` de esas sesiones (o que confirme que no lo tiene) y complétalas en
   esta rebanada.
4. Si depende de una decisión `D<n>` que no está decidida en §5.7, detente y
   pregunta.
5. Crea la rama desde `main`.

### Durante
- Solo el alcance de la rebanada (`slices/R<n>.md`) y las instrucciones del usuario. No
  adelantes trabajo de otras.
- TDD: cada cambio de comportamiento empieza con un test en rojo, visto antes
  de implementar. En un refactor de arquitectura, borra o baja su entrada de la línea base, confirma que el test falla con esa violación y corrige hasta verde.
- La línea base **solo se achica**. Si un archivo que mueves tiene entradas, o
  aparece una violación nueva, detente y avisa. Nunca agregues líneas.
- Al activar `ARCH_REQUIRE_MATERIAL=1`, un conjunto que quedará vacío para
  siempre (sin eventos, puertos sin errores declarados) se exime en
  `tools/architecture/material-exempt.txt`. **Agregar una exención requiere
  una persona; quitarla, no.** Agregarla apaga una regla: nunca la escribes
  tú. Propón la línea y su motivo, y el usuario la agrega a mano (el hook te
  bloquea). Quitarla endurece la verificación, igual que achicar la línea base:
  cuando el test pide borrarla (el conjunto dejó de estar vacío), bórrala tú
  en la misma rebanada, y el hook lo deja pasar.
- **Movimientos.** Un archivo que se mueve o se renombra lo hace en un commit
  propio, con el contenido idéntico (`git show -M` da 100 % de similitud). Ese
  commit solo ajusta, en otros archivos, las rutas que hacen falta para
  compilar: declaraciones de módulo, imports y manifiestos que lo nombran.
  Reunir archivos, partirlos o cambiar lo que dicen va en otro commit, antes o
  después. Así la revisión del movimiento es mecánica, y el trinquete (que no
  sigue los movimientos) no pierde una violación por el camino. Verifícalo con
  `python3 "${CLAUDE_SKILL_DIR}/scripts/check_moves.py" [<commit>]`, y anota su
  salida en el PR. Partir un crate legacy en crates por capa es un movimiento
  con más cambios de rutas: sigue la receta del README del stack («Separar un
  contexto legacy en crates por capa») y verifica con `--split-legacy`.
- La red de seguridad (tests de caracterización) no se modifica, salvo los
  cambios de contrato de §5.5 para esta rebanada.
- **Un cambio de contrato en un helper compartido.** Si el contrato que cambia
  lo afirma un helper de caracterización que usan varios contextos (un
  `assert_error` que pasa de `{code,message}` a Problem Details), partir la
  rebanada por contexto deja a la primera mitad sin salida limpia: cambiar el
  helper rompe los tests del otro contexto, y no cambiarlo la deja sin su
  rojo. Se decide al planificar (§5.7), también si la partición es
  condicional («si pasa de N líneas»), no a mitad de la rebanada:
  - **No partir** (por defecto, si cabe en una rebanada): una sola rebanada
    cambia el helper y todos sus usos.
  - **Partir con los dos helpers a la vez:** la primera mitad agrega, en el
    módulo común de la red de seguridad y junto al viejo, el helper con el
    formato nuevo (`assert_error_v2`, o el nombre que no choque con otro
    helper) y migra a él sus tests, que ven su rojo. El viejo vive hasta la
    segunda mitad, que migra el resto (también con su rojo: los tests fallan
    contra el código de su contexto sin cambiar) y lo borra. Cada test cambia
    una vez, cada mitad es un PR en verde, y ninguna rebanada intermedia suma
    usos del viejo. Agregar el helper nuevo es un cambio de contrato de §5.5,
    no una adaptación mecánica.
  - La variante inversa (el helper cambia en el lugar y un interino conserva
    el formato viejo para la otra mitad, como `assert_legacy_error` en
    kumenity R30a) funciona, pero es peor: los tests de la otra mitad cambian
    dos veces, y el primer cambio, sin rojo. Si se usa, §5.5 lo dice.

  Cada fila de §5.5 lista los tests que cambian en esa mitad, sean del
  contexto que sean: un componente transversal (un middleware) puede cambiar
  tests del otro contexto en la primera mitad.
- Sigue el "Ritual de rebanada" de §5.1 (commits, limpieza). Si falta, usa la
  convención del repo y anota la fricción en §6.

### Al terminar
1. El CI local del stack en verde (en Rust: `cargo fmt --check`, `cargo clippy
   --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`).
2. `architecture-reviewer` sobre el diff. Aplica lo de esta rebanada; lo demás
   se anota en `## Resultado` de `slices/R<n>.md`.
3. Actualiza el inventario (`resuelto (<commit>)`), §5.6 y, si cambió un
   contrato, §5.5. **Lo cerrado sale del documento vivo en este mismo PR**, a
   `archive.md`, como dice "Cómo mantener este archivo": filas resueltas o
   descartadas, dudas resueltas, filas hechas de §5.5, tests de §5.6 que
   quedaron en cero, el texto completo de las decisiones nuevas y fricciones
   corregidas. El resultado (commits, rojo visto, revisor) va en
   `slices/R<n>.md`, que pasa a `archive/R<n>.md` con `git mv`, y su línea
   sale del índice de §5.3. Si con eso otra rebanada queda sin dependencias
   pendientes, su estado pasa a *lista*.
4. Push y PR si el usuario lo pidió o si el "Ritual de rebanada" de §5.1 dice
   que siempre. Si no, deja la rama con sus commits
   y pon el texto del PR en el reporte: resumen, tests nuevos con su rojo,
   entradas borradas de la línea base y cambios de contrato.
5. Si hay PR, su base debe ser `main` (en GitHub, `gh pr view --json
   baseRefName`). Si es otra rama, corrige la base antes de seguir.
6. Fila en `costs.md` con el número de PR y `Tokens: pendiente`. El costo de la
   sesión no lo puedes leer: lo informa `/cost`.
7. Fricciones con el harness, en §6.
8. Reporta: comprobaciones previas, commits, rojo y verde, revisor y
   desviaciones respecto de lo pedido. **Termina el reporte pidiéndole al
   usuario que corra `/cost` y lo pegue**, para completar la fila. Si lo pega
   antes de cerrar la sesión, complétala y súmala al PR.

## 3. Replanificar

En cada punto de replanificación sigue §5.9 de la plantilla. Lo que cambie del
plan va en un PR de solo documentación antes de la rebanada siguiente, con su
fila en `costs.md` y el mismo cierre: `Tokens: pendiente` y el pedido del
`/cost`. Aquí sí se leen `costs.md` (paso 4 de §5.9) y, por secciones, lo de
`archive.md` que haga falta para revisar el plan; el detalle del punto hecho se
escribe en `archive.md` (paso 5).

## 4. Sincronizar con el harness (`sincronizar <tag>`)

Cuando el proyecto copia `tools/architecture` de una versión nueva del harness.
Si el CHANGELOG de esa versión (o de las que salta) cambia la clave o el conteo
de las entradas, la línea base tiene que volver a llenarse. Es la única
excepción a "solo se achica", y por eso tiene su propio procedimiento:

1. Rama desde `main` y **PR propio, sin cambios de código** de producción: así
   la diferencia en la línea base solo puede venir del harness. Si una
   rebanada está abierta, termina antes.
2. Comprueba la variable: `echo $CRAFT_BACKEND_BASELINE_INIT` tiene que dar `1`.
   Si no, detente: el usuario reabre con `CRAFT_BACKEND_BASELINE_INIT=1 claude
   --continue` (exportarla a mitad de sesión no llega al hook). Comprueba
   también que el plugin instalado es el del `<tag>`: la `version` de
   `${CLAUDE_SKILL_DIR}/../../.claude-plugin/plugin.json` coincide con el tag
   (sin la `v`). La plantilla que se copia y se compara es la del plugin
   instalado; si no coincide, detente y avisa.
3. Guarda la línea base vigente: `git show main:tools/architecture/baseline.txt
   > /tmp/baseline-old.txt`.
4. Copia `tools/architecture` del `<tag>` (en Rust, de la plantilla del stack)
   sin tocar las entradas de `baseline.txt` ni las exenciones de
   `material-exempt.txt` (de los dos sí se copia la cabecera nueva), y conserva
   lo que el proyecto adapta (anótalo en el PR). Vacía las entradas (deja la cabecera nueva) y escribe las que
   imprimen los tests, como en el paso 4 de "Empezar": el volcado a
   `/tmp/baseline-entries.txt` y después Write, nunca `>>`. No las escribas a
   mano.
   Si un test falla por una exención de `material-exempt.txt`: si el tag
   renombró el test o el texto del conjunto, detente y propón al usuario la
   línea renombrada según el CHANGELOG (él la escribe); si el test pide
   borrarla porque el conjunto ya tiene material, bórrala tú y anótalo en el
   PR.
5. Con la línea base nueva en verde, corre los tests de arquitectura con
   `ARCH_REQUIRE_MATERIAL=1` (en Rust, `ARCH_REQUIRE_MATERIAL=1 cargo test -p
   architecture --no-fail-fast`). Una versión nueva puede traer un conjunto que
   en este proyecto queda vacío: necesita una exención nueva (propónla con su
   motivo; la escribe el usuario). Si el proyecto todavía no activa la variable
   en su CI, anota el resultado en el PR sin agregar exenciones.
6. Compara lo que el proyecto copió de la plantilla fuera de `tools/architecture`
   (en Rust: `kernel/`, `edge/*`, `infrastructure/*`, el `Cargo.toml` raíz
   —`members`, `[workspace.dependencies]` con sus features y los lints de
   `[workspace.lints]`—, las features que cada miembro pide a sus dependencias
   heredadas, `clippy.toml` y `rustfmt.toml`) con la plantilla del
   tag, que está en `${CLAUDE_SKILL_DIR}/../rust-stack/references/template/`:
   `diff -ru <plantilla>/kernel/src kernel/src`, y lo mismo con cada crate
   copiado. Separa lo que el proyecto adaptó a propósito (está en §5.1 o en el
   archivo de una rebanada) de lo que la versión nueva cambió. Cada cambio de la
   plantilla va al PR con la rebanada que lo adopta; en este PR no se copia
   código de producción.
7. Compara la línea base con el script de esta skill: `python3
   "${CLAUDE_SKILL_DIR}/scripts/compare_baseline.py" /tmp/baseline-old.txt
   tools/architecture/baseline.txt` (`${CLAUDE_SKILL_DIR}` es el directorio de
   este archivo, no el del proyecto). Agrupa en: se mantienen, cambian de clave (mapeo viejo → nuevo),
   desaparecen, bajan o suben de conteo, y nuevas.
8. **Si algo desaparece o baja (salida 1), detente y avisa.** Sin cambios de
   código, nada debería cerrarse: puede ser un cierre en falso (la versión nueva
   dejó de detectar la violación). No lo expliques tú; lo decide el usuario
   con evidencia.
9. Cada entrada nueva o que sube necesita un ID del inventario (uno existente o
   el siguiente libre de su regla) y una rebanada que la cierre. Actualiza §2,
   §5.6 (y el `slices/R<n>.md` de la rebanada que la cierra) y la fila de §5.10
   en `archive.md`. Lo mismo con cada cambio de la plantilla del paso 6: va al
   `slices/R<n>.md` de la rebanada que lo adopta o, si todavía no hay una, a una
   línea nueva del índice de §5.3.
10. El análisis completo del script y la comparación del paso 6 van en el
    cuerpo del PR. El PR se abre como en las rebanadas: si el usuario lo pidió
    o si el "Ritual de rebanada" de §5.1 dice que siempre.
11. Fila en `costs.md` con `Tokens: pendiente`, y termina el reporte pidiendo el
    `/cost`, como al cerrar una rebanada.
