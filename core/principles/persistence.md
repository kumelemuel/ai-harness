# Principios — Persistencia por contexto

> **Estado:** v0.1
> **Relacionados:** [HEX-1](hexagonal.md) (sin dependencias entre contextos), [HEX-5](hexagonal.md) (puertos `Repository`, `Client` y `UnitOfWork`), [ERR-1](errors.md) y [ERR-3](errors.md) (lo esperado como valor), [TDD-2](tdd.md) (baterías de contrato).
> **Origen:** diseño de la persistencia políglota para kumenity-backend-rust (2026-12). Pendiente de validar con un adaptador real.

Formato de cada principio: ver [README](README.md). La skill
`persistence-decision` guía la decisión y produce su ADR con la plantilla
[`templates/backend/adr.md`](../../templates/backend/adr.md). La traducción a
cada stack vive en [`stacks/`](../../stacks/README.md).

---

## PER-1 — La persistencia se decide por contexto, y la decisión queda en un ADR

**Regla.** Cada contexto delimitado elige su almacén a partir de la forma de sus agregados, sus consultas, sus restricciones, sus transacciones, la evolución de su esquema, su volumen y su costo operativo, y lo registra en un ADR con disparadores de reevaluación. Por defecto, **una base por contexto**. Que un agregado use otra base que el resto de su contexto es una excepción, con un ADR propio, y solo se admite si:

1. no es un modelo de lectura, un registro de solo escritura, un índice de búsqueda ni una caché (eso es un almacén especializado alimentado por eventos, no un agregado), y
2. no tiene un modelo y un lenguaje propios que indiquen otro contexto (eso es separar el contexto).

Un objetivo que no viene del dominio (aprendizaje, caso de estudio, preparación para un crecimiento previsto) es una razón válida si el ADR lo nombra como tal y le fija disparadores.

**Fundamento.** La base es la decisión técnica más cara de revertir de un contexto. Sin un registro, nadie sabe qué supuesto la justificó ni cuándo dejó de valer; con disparadores observables, la revisión llega por una señal y no por una intuición. Una base por contexto mantiene un solo almacén que operar, migrar y probar por contexto. Cada base extra suma un adaptador, una outbox y un contenedor en los tests.

**Violaciones típicas.** Elegir la base del proyecto anterior sin evaluar los agregados. Un ADR sin alternativas o con disparadores vagos ("si crece mucho"). Un modelo de lectura promovido a agregado para justificar una segunda base. Un objetivo de aprendizaje presentado como necesidad del dominio.

**Verificación.** Que la decisión esté bien razonada lo revisa `architecture-reviewer`. Que cada contexto con un módulo de persistencia por tecnología tenga su ADR, con filas en las alternativas y en los disparadores, lo verifica un test de arquitectura (en Rust, `tests/persistence.rs::per_1_*`).

---

## PER-2 — Entre contextos solo hay referencias por identidad

**Regla.** Un contexto guarda la identidad de lo que pertenece a otro (`OwnerId`), nunca su estado ni una relación de base de datos con él: sin claves foráneas, joins, vistas, tablas o colecciones compartidas, ni transacciones que abarquen dos contextos. Vale igual si los contextos comparten servidor de base o si usan bases distintas.

- **Consultas** a otro contexto: un puerto `Client` en el contexto que consulta, con su propio lenguaje (HEX-5). Lo implementa una capa anticorrupción del consumidor, que llama al caso de uso del proveedor y traduce. Vive en un módulo de puente propio. Del consumidor ve lo mismo que su infraestructura: el puerto y el dominio en que habla. Del proveedor, solo el contrato del caso de uso, nunca su dominio. Ninguna infraestructura. Ningún contexto depende del otro: el puente depende de los dos. No vive en el kernel (que no tiene modelo de negocio, HEX-8) ni en el composition root (que cablea pero no implementa, HEX-5).
- **Operaciones** que cruzan contextos: eventos de dominio, publicados con una outbox en la base del contexto que los emite y consumidos de forma idempotente. Se implementa con el primer flujo que lo necesite.

**Fundamento.** Una clave foránea entre contextos ata su ciclo de vida, sus migraciones y su despliegue: ya no se puede mover uno a otra base o a otro servicio sin tocar el otro. La identidad sola sobrevive a cualquier cambio de almacén. La capa anticorrupción mantiene cada modelo intacto: el consumidor no aprende el lenguaje del proveedor.

**Violaciones típicas.** Una migración de `communities` con `REFERENCES accounts(id)`. Un join a una tabla de otro contexto "porque está en la misma base". Copiar el nombre del dueño en la comunidad sin un evento que lo mantenga. Un adaptador que lee directo la tabla de otro contexto en vez de llamar a su caso de uso. Una transacción que escribe en dos contextos.

**Verificación.** Las migraciones, las consultas y los adaptadores los revisa `architecture-reviewer`. Las dependencias entre contextos y las del puente las verifica un test de arquitectura (en Rust, `tests/dependencies.rs::hex_1_*` y `per_2_*`). Las claves foráneas hacia tablas que no crean las migraciones del mismo contexto las verifica un test sobre las migraciones (en Rust, `tests/persistence.rs::per_2_migrations_*`).

---

## PER-3 — El almacén garantiza la unicidad y las restricciones

**Regla.** Una unicidad o una restricción que la base puede garantizar la garantiza la base (índice único, restricción), y el puerto la devuelve como **éxito** con un valor que nombra la respuesta, no como un error técnico ni como una lectura previa:

- El alta es su propia operación (`insert`), separada de la actualización (`save`): actualizar un agregado no debe chocar con su propia clave.
- `insert` devuelve un tipo nombrado por concepto, en los DTO del puerto (HEX-6), con una variante por respuesta: guardado, o ya existe, y cuál clave chocó si hay más de una (`CommunityInsertion::Inserted`, `CommunityInsertion::SlugTaken`).
- Es éxito porque el almacén **respondió** sobre su estado, como un `ModerationVerdict` de rechazo (ERR-3). El caso de uso decide que eso es un conflicto (ERR-1). Que el almacén no responda sigue siendo árbol B.

Una lectura antes de escribir se admite como optimización (fallar rápido, no llamar a un tercero), nunca como la garantía. El adaptador en memoria la garantiza con la misma atomicidad, y la batería de contrato del puerto incluye un caso de alta duplicada y uno de altas concurrentes.

**Fundamento.** "Leer y después escribir" tiene una ventana: dos peticiones simultáneas pasan la lectura y las dos escriben. Solo el almacén ve las dos escrituras a la vez. Devolverlo como un valor sigue ERR-1 y ERR-3: el caso de uso decide que existir es un conflicto, y una falla del almacén sigue siendo árbol B.

**Violaciones típicas.** Un handler que hace `find_by_slug` y, si no hay nada, `save`, sin índice único detrás. Un adaptador que deja pasar la violación de unicidad como `Fault` (un 500 en vez de un 409). Un adaptador en memoria que compara y guarda en dos bloqueos distintos.

**Verificación.** La forma del puerto y del handler la revisa `architecture-reviewer`. La atomicidad la comprueba la batería de contrato de cada puerto con unicidad (TDD-2); que cada una tenga sus casos de duplicado y de concurrencia lo verifica un test de arquitectura (en Rust, `tests/contracts.rs::per_3_*`).

---

## PER-4 — La tecnología de persistencia queda en su propio módulo

**Regla.** El driver de una base, su cliente y lo que solo sirve para probarla (contenedores) viven en un módulo de build por tecnología y contexto, separado de la infraestructura en memoria. El dominio, la aplicación, sus tests y el adaptador en memoria no compilan drivers. El composition root elige el adaptador por configuración.

**Fundamento.** Un driver arrastra dependencias, tiempo de compilación y a veces un servicio para los tests. Si vive con el resto de la infraestructura del contexto, cada test unitario y cada desarrollo local los pagan. Separado, se paga solo donde se usa, y cambiar de base es cambiar un módulo.

**Violaciones típicas.** `sqlx` en el crate de infraestructura que también tiene el adaptador en memoria. Un driver en `application` para usar su tipo de error. El composition root que nombra tipos del driver en vez de pedirle al módulo de la tecnología que se conecte.

**Verificación.** Un test de arquitectura sobre las dependencias declaradas, en todas las secciones (en Rust, `tests/persistence.rs::per_4_*`).

---

## Relaciones entre contextos

Para no confundir patrones del mapa de contextos:

| Pieza | Relación | Qué comparte |
|---|---|---|
| Kernel (HEX-8) | Técnica: tipos de resultado, fallas y capacidades | Ningún modelo de negocio. No es un *shared kernel* de DDD |
| Capa anticorrupción (PER-2) | Del consumidor: traduce al lenguaje del consumidor | Nada: llama al caso de uso del proveedor |
| Eventos entre contextos (PER-2) | Publicados por el proveedor, consumidos de forma idempotente | El contrato del evento de integración (dónde vive: decisión abierta) |
| Identidad (PER-2) | Referencia | Solo el identificador |

Un modelo compartido de verdad entre dos contextos (*shared kernel* de DDD) sería una decisión propia, con su ADR. No es el lugar de las capas anticorrupción.

---

## Antipatrones

| En vez de | Usar |
|-----------|------|
| Una base por costumbre | Evaluar los agregados y registrar un ADR (PER-1) |
| Una segunda base para un modelo de lectura | Un almacén especializado alimentado por eventos (PER-1) |
| Una clave foránea a otro contexto | Su identidad como value object propio (PER-2) |
| Leer la tabla de otro contexto | Puerto `Client` y capa anticorrupción (PER-2) |
| `find` y después `save` para la unicidad | Índice único e `insert` con su respuesta (`SlugTaken`) (PER-3) |
| El driver junto al adaptador en memoria | Un módulo por tecnología y contexto (PER-4) |

---

## Decisiones abiertas

- **Dónde vive el contrato de un evento de integración.** Un evento de dominio es del contexto que lo emite; su consumidor en otro contexto no puede depender de ese dominio (HEX-1), y el kernel no admite vocabulario de negocio (HEX-8). Se decide con el primer flujo entre contextos, junto con la outbox.
