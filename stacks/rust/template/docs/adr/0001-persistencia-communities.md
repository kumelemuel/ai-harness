# ADR 0001: `communities` persiste en PostgreSQL

| Campo | Valor |
|---|---|
| Estado | Aceptado |
| Fecha | 2026-12-08 |
| Tema | persistencia |
| Contextos | `communities` |
| Reemplaza | ninguno |
| Reemplazado por | ninguno |

## Contexto

`communities` guarda comunidades: un dueño (`OwnerId`, identidad de una cuenta
de `iam`), un slug único, un nombre y si es pública. Sus casos de uso hoy son
crear una comunidad y consultar si un slug está libre.

### Agregados

| Aspecto | `Community` |
|---|---|
| Tamaño | Cinco campos, sin colecciones. Se lee y se escribe entero |
| Crecimiento | Acotado: no contiene miembros ni historial. Los miembros, cuando lleguen, son su propio agregado (`Membership`, por identidad) |
| Invariantes | El slug es único entre todas las comunidades; el nombre y el slug son válidos por construcción |
| Concurrencia | Baja por instancia. La contención real es entre altas con el mismo slug |
| Ciclo de vida | Se crea, se renombra; todavía no se archiva ni se borra |

**Hechos.** La consulta es por slug. La unicidad del slug tiene que
garantizarla el almacén (PER-3): dos altas simultáneas pasan cualquier lectura
previa. No hay transacciones de más de un agregado. El historial de eventos de
`communities` es un registro de solo escritura alimentado por eventos, no un
agregado: se decide aparte.

**Supuestos.** Menos de 100 000 comunidades y menos de 50 altas por minuto el
primer año; un esquema que cambia poco.

### Objetivos que no vienen del dominio

- **Ejemplo de la plantilla.** Este contexto es el ejemplo de un adaptador de
  persistencia real del harness (`craft-backend`): muestra un crate por
  tecnología, migraciones, la unicidad en el almacén y la batería contra un
  contenedor. Con un adaptador en memoria bastaría para el dominio de hoy.

## Decisión

`communities` persiste en PostgreSQL, en `contexts/communities/infrastructure-postgres`
(`PostgresCommunityAdapter`), con migraciones versionadas embebidas, queries
comprobadas en ejecución y la unicidad del slug en un índice único con nombre
(`communities_slug_key`). El adaptador en memoria se queda para desarrollo
local y tests HTTP; el composition root elige con `COMMUNITIES_STORE`.

## Alternativas consideradas

| Alternativa | A favor | En contra | Por qué no |
|---|---|---|---|
| MongoDB | El agregado es un documento chico que se lee entero | La unicidad exige un índice creado al arrancar y distinguir el índice que chocó; los reportes futuros (altas por mes) son más naturales en SQL | Nada del dominio lo pide, y el ejemplo de la plantilla gana con un índice único declarativo |
| Solo en memoria | Sin infraestructura ni costo de compilación | No persiste; no muestra la garantía del almacén | No sirve como ejemplo de persistencia real |

## Consecuencias

- **Lo que se gana:** la unicidad del slug la garantiza la base; el ejemplo
  ejercita las reglas `per_1_*` y `per_4_*` sobre un crate real.
- **Lo que cuesta:** el grafo del workspace pasa de 121 a 327 paquetes y la
  compilación en frío de unos 11 a unos 22 s; un job de CI con Docker para la
  batería; la variable `COMMUNITIES_STORE` obligatoria al arrancar.
- **Lo que queda obligado:** sin claves foráneas hacia `iam` (PER-2, revisor);
  el driver solo en `infrastructure-postgres` (PER-4, `per_4_*`); la batería de
  contrato con su caso concurrente pasa contra la base real (PER-3, job de CI).

## Disparadores de reevaluación

| Señal | Dónde se observa | Umbral | Qué se revisa |
|---|---|---|---|
| Comunidades guardadas | `SELECT count(*) FROM communities` | > 100 000 | Índices, particionado o la base del contexto |
| Altas por minuto | Métricas del endpoint de creación | > 50 sostenidas una semana | Contención en el índice del slug |
| Un caso de uso escribe más de un agregado | Revisión de un PR | El primero | `UnitOfWork` y outbox (guía del stack) |
| El ejemplo deja de ser necesario | Una versión del harness sin la plantilla Rust como ejemplo de persistencia | La primera | Si el contexto vuelve a solo memoria |
