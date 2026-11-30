# Adopción del harness craft-backend: costos

<!--
Plantilla de la skill `craft-backend:adoption`. Va a
`docs/harness-adoption/costs.md`.
-->

§5.8 de [`../harness-adoption.md`](../harness-adoption.md).

### 5.8 Registro de rebanadas

Una fila por rebanada, sincronización o punto de replanificación. La fila y el
`resuelto (…)` del inventario se escriben en el mismo PR, con el número de PR;
el commit de `main` (que cambia con un squash) se completa en el PR siguiente.

**Tokens** es el consumo de la sesión que hizo el trabajo, lo que informa
`/cost` al cerrarla. El agente no puede leerlo: escribe `Tokens: pendiente` y le
pide al usuario que pase el `/cost`. La sesión siguiente completa las filas que
sigan en `pendiente` con lo que el usuario pegó, o le pregunta. **Revisor** dice
si se corrió `craft-backend:architecture-reviewer` y, si no, por qué.

| Rebanada | PR | Commit | Toolchain | Tokens | Revisor | Notas |
|---|---|---|---|---|---|---|
