# Principios — Manejo de errores

> **Estado:** v0.2
> **Origen:** destilado de un proyecto Java 21 + Spring Boot con 7 ADR. Validado en Rust ([stacks/rust](../../stacks/rust/README.md): plantilla y migración de `communities` en kumenity-backend-rust). Pendiente de validar en Kotlin y TypeScript.
> **Relacionados:** [hexagonal.md](hexagonal.md) (`HEX`), [verification.md](verification.md) (`VER`).

Formato de cada principio: ver [README](README.md).

---

## ERR-1 — Dos árboles de errores que no comparten jerarquía

**Regla.**

- **Árbol A — esperado.** El caso de uso puede y debe ramificar: el colaborador no completó, o el input viola una regla. Se **devuelve** dentro de `Result<T, E>`.
- **Árbol B — excepcional.** No hay interpretación de negocio razonable en ese punto: infraestructura no declarada, invariante interno roto, error de programación. Se **propaga** y se resuelve en el borde.
- Un error de negocio y una señal excepcional **nunca** comparten tipo base.
- `Result` es propio o nativo del lenguaje, con API mínima: `ok`, `err`, `map`, `flatMap`, `mapError`, `fold`. **Sin `getOrThrow`**: reintroduce el árbol B por la puerta trasera.
- Búsquedas `find*` devuelven opcional; el handler convierte "vacío" en `NotFound` solo cuando el caso de uso exige existencia.
- Si un caso de uso no tiene árbol A, no tiene tipo de error.
- Ningún error del árbol A se convierte en árbol B de forma implícita: si un fallo de negocio debe tratarse como excepcional (p. ej. datos persistidos corruptos), la conversión se escribe a mano y con contexto.
- Un fallo excepcional nunca se convierte en éxito ni en un valor de reemplazo. La única forma transitoria de no propagarlo es fallar fuerte, en el commit que vuelve falible la firma de un puerto y hasta el siguiente, que trae la propagación con su test (`TDD-1`).

**Fundamento.** La firma es el contrato: quien llama no puede olvidar un fallo de negocio. Mezclar los dos árboles obliga a capturar lo que no se puede manejar o permite ignorar lo que sí.

**Violaciones típicas.** Lanzar excepciones genéricas para reglas de negocio. Un `catch` amplio que convierte fallos de infraestructura en errores de negocio. Un mecanismo de conversión automática (`?`, un `catch` genérico) que absorbe errores de negocio en el canal excepcional.

**Verificación.** Test de arquitectura: tipos de error del árbol A no extienden la jerarquía de excepciones. Tests de caso de uso afirman sobre `Result`, no sobre excepciones.

---

## ERR-2 — Contrato de error acotado por caso de uso

**Regla.**

- Cada caso de uso con árbol A tiene su propio tipo cerrado `{Verb}{Noun}Error`, junto a su handler en `application/commands/{caso}` o `application/queries/{caso}`. **Solo admite las variantes que ese caso de uso puede producir.**
- Las variantes (hojas) se comparten dentro del bounded context (`Validation`, `NotFound`, `Conflict`, `DependencyUnavailable`…) y viven en `application/errors`, ya que `api` solo ve `application` (`HEX-1`). Una hoja declara a qué contratos pertenece.
- Lo que una hoja nombra (el campo de `Validation` o `ContentRejected`, el recurso de `Conflict` o `NotFound`) es un **tipo cerrado del caso de uso** (`{Verb}{Noun}Field`, `{Verb}{Noun}Resource`), no un texto libre ni un tipo de todo el contexto: solo lo que ese caso de uso emite. El borde le asigna su código sin comodín, un campo nuevo no compila hasta tener el suyo, y el `fold` no tiene brazos para campos o recursos que su caso de uso no produce. La hoja se comparte; su tipo de campo o recurso, no (en Rust, `Validation<F>`). Si un campo se rechaza por varios motivos, cada uno con su código para el cliente, el motivo es un tipo cerrado que viaja en la variante del campo (`CreateCommunityField::Owner(OwnerRejection)`), no una hoja nueva.
- No existe un error global del contexto en la firma de los casos de uso.
- El handler traduce errores de dominio y de puertos a **una hoja plana** que su contrato admite. No se envuelven (`FromDomain`, `FromVault`).
- La semántica de un mismo fallo **la decide el producto, por caso de uso**: el mismo rechazo puede ser un estado de éxito en un caso de uso y un error en otro.
- **Criterio de corte:** si el caso de uso **persiste un estado de negocio** (rechazado, fallido) y responde con éxito, ese resultado **no es error**: viaja en el `Response`. Es error (una hoja del contrato) si el caso de uso **aborta**: no deja estado nuevo, o revierte el que había tomado, y el cliente tiene que corregir o reintentar.

**Fundamento.** Exhaustividad real: el `match` de cada caso de uso no incluye variantes imposibles. Envolver reabre el catálogo del dominio o del puerto en la frontera. Hojas compartidas evitan duplicar tipos sin perder el acotamiento.

**Violaciones típicas.** Un `AppError` con veinte variantes en todas las firmas. Asumir que un fallo significa lo mismo en todos los flujos. Una hoja de error para un rechazo que el caso de uso ya guardó como estado del agregado. Exponer un error de dominio directamente en el contrato del caso de uso.

**Verificación.** Compilador (exhaustividad) + tests por variante admitida.

---

## ERR-3 — Semántica de adaptadores: "respondió" frente a "no pudo completar"

**Regla.**

- Si el colaborador **respondió** (aprobó, rechazó, evaluó), eso es **éxito** del puerto, aunque la respuesta sea negativa para el negocio. El rechazo viaja en el DTO.
- Si el colaborador **no pudo completar** (no encontrado, timeout, caída), eso es un error **declarado** en la firma del puerto (`{Contrato}Error`).
- El adaptador cumple la firma: lo declarado → `err`; cualquier otra falla técnica → árbol B. **El adaptador no decide qué ramificará el caso de uso.**
- **Éxito degradado.** Un colaborador que el caso de uso llama **después** de confirmar su estado (sincronizar con otro sistema, notificar) no revierte el caso de uso si falla. Su puerto declara el error, y el caso de uso lo registra en el estado (`synced = false`) para reintentarlo o conciliarlo después. No es una hoja del contrato ni un `Fault`: el caso de uso ya cumplió.

Ejemplo: al crear una comunidad, el caso de uso le pide a un `ModerationGateway` que revise el nombre (`ReviewContentRequest`). Si el servicio de moderación responde que no es aceptable, el puerto devuelve `ok` con un `ModerationVerdict` de rechazo (`Rejected`, con su motivo), y el caso de uso decide qué hacer: en `CreateCommunity`, la hoja `ContentRejected`. Si el servicio no responde a tiempo, devuelve `err(ModerationError.Unavailable)`, declarado en la firma, y el caso de uso lo traduce a la hoja `DependencyUnavailable`.

**Fundamento.** Separa la respuesta de negocio de la disponibilidad técnica y mantiene la decisión de negocio en el núcleo.

**Violaciones típicas.** Un adaptador que convierte un rechazo de negocio en excepción. Un adaptador que "ayuda" al caso de uso devolviendo un error ya pensado para HTTP. Un caso de uso que falla, o revierte un estado ya confirmado, porque no respondió un sistema al que solo había que avisar.

**Verificación.** Un caso por resultado en la batería de contrato del puerto (`TDD-2`): uno por cada respuesta (aprobar, rechazar) y uno por cada variante declarada. La forma de provocar cada resultado es un parámetro de la fábrica del adaptador (el escenario), así que la ejecutan el doble y todos los adaptadores reales. Un adaptador que no puede producir un escenario (un `NoOp` no rechaza ni falla) lo declara de forma explícita, con su motivo; nunca se salta el caso en silencio.

---

## ERR-4 — El transporte se traduce solo en el borde

**Regla.**

- Códigos HTTP (o de cualquier transporte) existen **solo** en `api`. El núcleo no conoce `HttpStatus`.
- El adaptador *driving* hace `fold` exhaustivo del error del caso de uso hacia el formato de transporte (para HTTP: RFC 9457 *Problem Details*), con helpers por hoja. El `fold` nombra cada variante del contrato y de los tipos cerrados de sus hojas: **sin brazo comodín** (`_`, una variable, `Err(_)`). Un comodín manda una variante nueva a una respuesta inventada en vez de no compilar. Lo que el borde no sabe traducir es un defecto del servidor, no un error del cliente: nunca un 400 genérico.
- Para clientes que ramifican por error, el Problem Details lleva un `code` estable como miembro de extensión (`COMMUNITIES_SLUG_ALREADY_EXISTS`). El código es vocabulario de transporte: lo asigna el adaptador *driving*, no el núcleo.
- El árbol B termina en un manejador global: respuesta genérica sin detalles internos, y registro a través de `FaultReporter`, capacidad técnica transversal del kernel (`HEX-8`).
- El núcleo no hace logging: no usa librerías de registro ni escribe en la salida. Ningún error, mensaje ni registro lleva datos sensibles ni secretos.
- **Registro de negocio.** Si el producto necesita dejar constancia de un resultado de negocio (una operación quedó rechazada o fallida), es un **puerto saliente** más que el handler invoca con un DTO propio y sin datos sensibles (`{Concepto}LogService`, rol `Service`). No es el `FaultReporter`: ese solo lo invoca el manejador global, y solo para el árbol B.

**Fundamento.** El núcleo sirve a cualquier transporte. Un manejador global es la red de seguridad del árbol B, no el mecanismo del árbol A.

**Violaciones típicas.** Un `if (error) return 404` dentro del handler. Un `_ => INVALID_REQUEST` en el `fold` para un campo que el borde no conoce. Mensajes de excepción con el payload del request. Un handler que invoca el `FaultReporter`, o que registra un resultado de negocio con un logger en lugar de un puerto.

**Verificación.** Test de arquitectura: el núcleo no importa tipos de transporte ni de logging, y fuera de los tests no escribe en la salida estándar ni de error con las primitivas del lenguaje; los adaptadores *driving* y el borde compartido tampoco, porque el árbol B lo registra el `FaultReporter`. Otro test lee los `fold` de los adaptadores *driving*: un `match` sobre un tipo cerrado de `application` o del kernel no tiene brazo comodín.

---

## Antipatrones

| En vez de | Usar |
|-----------|------|
| Excepciones para fallos de negocio | `Result` (árbol A) |
| `getOrThrow` | `fold` / `match` exhaustivo |
| Error global del contexto en las firmas | `{Verb}{Noun}Error` acotado |
| Errores envueltos (`FromDomain`) | Hoja plana del contrato |
| Adaptador que lanza ante un rechazo de negocio | Rechazo como éxito del puerto, en el DTO |
| Código de transporte en el núcleo | Traducción en `api` |
| Logging en el núcleo | Registro vía `FaultReporter` (`HEX-8`) desde el manejador global |

---

## Decisiones por stack

- **Árbol B en Rust:** resuelto en [`stacks/rust`](../../stacks/rust/README.md) (RS-2): `Fault` opaco propagado con `?` dentro de `Failure<E>`, y `panic!` solo para invariantes rotos.
