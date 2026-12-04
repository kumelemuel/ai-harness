---
name: hexagonal-architecture
description: Reglas de arquitectura hexagonal (puertos y adaptadores) para backends. Usar SIEMPRE antes de crear o modificar casos de uso, handlers, puertos, adaptadores, agregados o el composition root en un proyecto con capas domain/application/api/infrastructure, y al revisar código de ese tipo de proyecto. No aplica a sitios web informativos.
---

# Arquitectura hexagonal

Fuentes completas con fundamentos:
- `references/hexagonal.md` — principios `HEX-1` a `HEX-8`.
- `references/verification.md` — `VER-1`.

Léelas cuando una regla de abajo no alcance para decidir, o cuando vayas a
desviarte de una: **no te desvíes sin citar el ID del principio y explicar por qué**.

Skills relacionadas: `error-handling` (todo lo que sea `Result`, tipos de error,
adaptadores que fallan, traducción a HTTP), `tdd` (cómo y en qué orden testear) y
`persistence-decision` (qué base usa un contexto, antes de su primer adaptador
de persistencia real).

## Disposición

```
{contexto}/
├── domain/                        Modelos y reglas. Sin puertos.
├── application/
│   ├── ports/
│   │   ├── inbound/               {Verb}{Noun}UseCase
│   │   └── outbound/              {Concepto}{Rol}
│   │       └── dtos/              {Contrato}Payloads
│   ├── commands/{caso}/           Command, Response, Error, Handler
│   ├── queries/{caso}/            Query, Response, Error, Handler
│   └── errors/                    Hojas de error compartidas
├── api/                           Driving. Solo ve application.
├── infrastructure/                Driven.
└── bootstrap/                     Composition root.
```

## Reglas operativas

**Dependencias (HEX-1, HEX-2, HEX-3)**
- `domain` → `application` → `api` | `infrastructure`. Solo hacia adentro.
- `api` ve **solo** `application`: nunca importa `domain` ni `infrastructure`.
  De `application`, solo el contrato del caso de uso (`ports/inbound`,
  `Command`/`Query`, `Response`, `Error`), nunca `ports/outbound`.
- `infrastructure` puede ver `application` y `domain`; nunca `api`.
- `domain` y `application`: solo lenguaje estándar + kernel. Sin anotaciones de
  framework ni librerías utilitarias.
- Los puertos viven en `application/ports`, **nunca** en `domain`. Diverge de
  Evans a propósito (sigue a Cockburn); no lo "corrijas".
- El cableado ocurre solo en el composition root, que expone el contrato y no
  la implementación.
- Autenticación: caso de uso del contexto de identidad, con su middleware en el
  `api` de ese contexto. El composition root lo aplica a las rutas de los demás,
  y la cuenta cruza como tipo del borde (`AuthenticatedAccount`). Nunca un
  `TokenVerifier` compartido ni un contexto que importe la identidad de otro.

**Casos de uso (HEX-4)**
- Un caso de uso = `{Verb}{Noun}UseCase` en `ports/inbound`, con un único `execute`.
  `execute` recibe solo su `{Verb}{Noun}Command` (o `Query`; la identidad del
  llamador va dentro) y devuelve su `{Verb}{Noun}Response` y su
  `{Verb}{Noun}Error`, definidos junto al handler. Nunca un error compartido.
  Sin datos que devolver, el `Response` es un tipo vacío, nunca la unidad del
  lenguaje (`()`, `void`).
  Sin árbol A, solo la falla excepcional y ningún tipo de error (ERR-1).
- Implementación `{Verb}{Noun}Handler` en `commands/{caso}` o `queries/{caso}`,
  objeto plano con inyección por constructor.
- `Command`/`Query`, `Response` y `Error` junto al handler, como tipos de
  primer nivel. **El contrato no expone tipos de `domain`.**
- El adaptador *driving* inyecta el `UseCase`, nunca el `Handler`.
- Reacción a un evento: `{Verb}{Noun}Subscriber` en `application/subscribers/`,
  nombrado por lo que hace, que implementa `{Concepto}EventSubscriber` (en
  `ports/inbound`, solo `on(evento)`). Lo invoca el despachador de
  infraestructura, así que sí recibe el evento de dominio.
- Pasos que comparten varios handlers: `{Verb}{Noun}Workflow` en
  `application/workflows/{verb_noun}/`, con su `{Verb}{Noun}WorkflowError` de hojas
  compartidas. No es caso de uso: sin puerto entrante, `api` nunca lo ve, y cada
  handler traduce su error con `match` exhaustivo. Nunca un handler que llama a otro.

**Puertos salientes (HEX-5)**
- Sufijo por rol: `Repository`, `Cache`, `Gateway` (tercero), `Client` (otro
  contexto o servicio propio), `Synchronizer`, `Publisher` (eventos de dominio en el proceso),
  `Service` (último recurso). **Prohibido `Port`.**
- Nombres propios, sin sufijo: `UnitOfWork`, la frontera transaccional. La
  declara `application`; nunca una anotación del framework en el handler.
  Adaptador `{Tecnología}UnitOfWorkAdapter`.
- Adaptadores: `{Tecnología}{Concepto}Adapter`, con el Concepto **sin** el sufijo
  de rol: `CommunityRepository` → `PostgresCommunityAdapter`, `InMemoryCommunityAdapter`.
  Nunca `PostgresCommunityRepositoryAdapter`.

**Vocabulario sin colisiones (HEX-6)**

| Frontera | Entrada | Salida |
|----------|---------|--------|
| Caso de uso | `Command` / `Query` | `Response` |
| Puerto saliente | `Request` (`ReviewContentRequest`) | Nombre del concepto (`ModerationVerdict`) |
| Transporte (`api`) | `{Caso}HttpRequest` | `{Caso}HttpResponse` |

- DTOs de puertos salientes en `ports/outbound/dtos/{Contrato}Payloads`, nunca
  anidados en la interfaz.
- Nunca `Command`, `Query`, `Response` ni `Result` como DTO de puerto saliente.

**Responsabilidades (HEX-7)**: la regla que más rompen los agentes
- El handler solo lee el input, carga, invoca al dominio, llama puertos y mapea.
- Si estás por escribir un `if` de negocio, una validación de campo o una
  transición de estado en el handler: **detente** y muévelo a un método del
  agregado que devuelva `Result`.
- Agregados inmutables, con comportamiento.
- **Eventos:** la transición del agregado registra el evento en el estado nuevo.
  El handler los toma (`take_events`), guarda el agregado sin eventos y, solo si
  guardó, publica por `{Concepto}EventPublisher` (rol `Publisher`), dentro del
  `UnitOfWork` si existe. El despachador es un adaptador de infraestructura.
- Una regla que no es de un solo agregado va en un **servicio de dominio**: sin
  estado, sin puertos ni E/S (el handler le pasa los datos), nombrado por la
  regla (`PasswordPolicy`), **nunca `…Service`**. `Service` solo es un rol de
  puerto saliente, de último recurso.

**Kernel compartido (HEX-8)**
- Solo primitivas y solo el lenguaje estándar: `Result`, los tipos de los dos
  árboles de error, los marcadores (`ValueObject`, `Entity`, `AggregateRoot`,
  `Identifier`, `DomainEvent`; `DomainError`/`ApplicationError` solo si el
  lenguaje los necesita para cerrar jerarquías entre módulos, como en Java) y las
  capacidades técnicas transversales. Los marcadores no tienen ítems (ni
  métodos ni tipos asociados): un marcador vacío. Un
  evento con instante lo recibe de `Clock`, nunca de una librería de fechas.
- Capacidades: lista **cerrada**, `Clock`, `IdGenerator`, `FaultReporter`.
  Técnicas, sin vocabulario de negocio, usadas por más de un contexto y con
  firma solo de tipos estándar y del kernel. Sin sufijo de rol: es la única
  excepción a HEX-3 y HEX-5. Agregar una exige cambiar HEX-8.
- Sus adaptadores sí siguen HEX-5, con el nombre completo como Concepto:
  `UuidIdGeneratorAdapter`, `SystemClockAdapter`. Viven en la infraestructura
  compartida (solo ve el kernel), nunca en la de un contexto.
- Nunca agregados, puertos de un contexto ni datos sensibles. Que varios
  contextos usen un trait no basta para llevarlo al kernel.

**Verificación (VER-1)**
- Si el proyecto tiene tests de arquitectura, córrelos al terminar.
- Si una regla de arriba es expresable como test y no lo tiene, propónlo.

## Al terminar un cambio

Revisa el diff contra esta lista. Para cambios no triviales en `application` o
`domain`, delega la revisión al subagente `architecture-reviewer`.
