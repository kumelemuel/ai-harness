# Stack — Rust

> **Estado:** v0.2 (2026-11-12)
> **Toolchain:** Rust estable, edición 2024 (verificado con 1.97).
> **Referencia ejecutable:** [`template/`](template/) — compila, todos los tests en verde
> (lo comprueba el [CI del harness](../../.github/workflows/harness.yml), que además corre
> clippy con el último nightly cada semana, para que la copia de `tools/architecture` pase
> también en un proyecto que fija un nightly) y los tests de arquitectura detectan cada violación (verificado inyectándolas).

Traducción de [`core/principles`](../../core/principles/README.md) a Rust. Los
principios no cambian; aquí se decide **cómo se expresan**.

---

## Decisiones del stack

| ID | Decisión | Motivo |
|----|----------|--------|
| RS-1 | **Un crate por capa, agrupados en carpetas por contexto**, incluido el `api` (driving) de cada contexto. Las versiones viven en `[workspace.dependencies]` y cada miembro las hereda | Cargo hace cumplir HEX-1/2/3 al compilar: lo que no está declarado no se puede importar. Cada contexto expone sus rutas; el composition root solo las compone. Una versión por dependencia evita que dos capas diverjan. |
| RS-2 | **Árbol B = `Fault` opaco + `panic!` solo para invariantes** | Rust no tiene excepciones. `Fault` viaja por `?` hasta el borde; `panic!` queda para bugs y lo captura `CatchPanicLayer::custom` en `apps/server`, que lo reporta por `unexpected`. |
| RS-3 | **Puertos async con `BoxFuture` del kernel** | `async fn` en traits no es compatible con `dyn`. `BoxFuture` es solo `std`, permite `Arc<dyn Puerto>` y no rompe HEX-2. |
| RS-4 | **Tests de arquitectura con `toml` + `syn`** en `tools/architecture` | Los tests de dependencias impiden *declarar* lo prohibido; los de nombres cubren lo que el compilador no ve (HEX-4/5/6). |

---

## Disposición (RS-1)

```
Cargo.toml                      workspace: members = ["kernel", "edge/*", "infrastructure/*", "contexts/*/*", "apps/*", "tools/architecture"]
kernel/                         Result nativo, Fault, Failure, BoxFuture, marcadores (los que usa la plantilla; HEX-8 admite también Entity e Identifier) y capacidades
                                (Clock, IdGenerator, FaultReporter). Solo std.
edge/http/                      Borde compartido: Problem Details, AuthenticatedAccount, unexpected(). → kernel
infrastructure/{tecnología}/    Infraestructura compartida: adaptadores de las capacidades del kernel
                                (infrastructure/stderr: StderrFaultReporterAdapter;
                                infrastructure/system: SystemClockAdapter;
                                infrastructure/uuid: UuidIdGeneratorAdapter). → kernel
                                Nunca en un contexto (hex_8_capability_adapters_*).
contexts/{ctx}/
├── domain/                     → kernel
├── application/                → kernel, {ctx}-domain
│   └── src/
│       ├── ports/inbound/      {verb}_{noun}.rs  → trait {Verb}{Noun}UseCase
│       ├── ports/outbound/     {concepto}_{rol}.rs → trait {Concepto}{Rol}
│       │   └── dtos/           {concepto}_payloads.rs: el contenedor {Contrato}Payloads es el módulo (si hace falta)
│       ├── commands/{caso}/    command.rs · response.rs · error.rs · handler.rs
│       ├── queries/{caso}/     query.rs · response.rs · error.rs · handler.rs
│       ├── subscribers/        {verb_noun}.rs → {Verb}{Noun}Subscriber (impl {Concepto}EventSubscriber)
│       ├── workflows/{verb_noun}/  workflow.rs ({Verb}{Noun}Workflow) · error.rs ({Verb}{Noun}WorkflowError)
│       ├── errors.rs           hojas compartidas (ERR-2)
│       ├── testing.rs          dobles (Fake…Adapter) + block_on, feature `testing`
│       └── testing/contracts/  {puerto}.rs: batería de contrato + macro {puerto}_contract!
├── infrastructure/             → kernel, {ctx}-domain, {ctx}-application. En memoria y sin drivers
├── infrastructure-{tecnología}/ → lo mismo + el driver de esa tecnología (PER-4): infrastructure-postgres…
└── api/                        → kernel, {ctx}-application, edge-http (+ axum, serde). Nunca domain.
    └── src/                    {Ctx}Api { use cases, faults }.protected()/public() → Router
bridges/{consumidor}-{proveedor}/  capa anticorrupción (PER-2): implementa un puerto `…Client` del
                                consumidor llamando a un caso de uso del proveedor. → kernel, los dos
                                application y el domain del consumidor; nunca el del proveedor ni una
                                infraestructura. `bridges/*` entra en
                                `members` con el primer puente (Cargo no admite un glob sin coincidencias)
apps/server/  (o app/)          composition root: cablea, no implementa
└── src/
    ├── main.rs                 lee la configuración, compone las rutas: iam.protect(ctx.protected())
    ├── config.rs               variables de entorno, una vez al arrancar (JWT_SECRET obligatorio)
    └── contexts/{ctx}.rs       construye adaptadores y handlers del contexto, devuelve su {Ctx}Api
tools/architecture/             tests de arquitectura (VER-1)
```

Nombres de crate: `{ctx}-domain`, `{ctx}-application`, `{ctx}-infrastructure`,
`{ctx}-infrastructure-{tecnología}`, `{ctx}-api` y `bridges-{consumidor}-{proveedor}`.
La carpeta de capa **debe** llamarse `domain`, `application`, `infrastructure`,
`infrastructure-{tecnología}` o `api`, y la de un puente, `{consumidor}-{proveedor}` con
dos contextos que existen: los tests de arquitectura clasifican por ubicación.

**`edge/http` es la única pieza compartida del anillo driving.** Contiene lo
transversal al transporte y solo ve el kernel; nunca tipos de un contexto. Un
`{ctx}-api` puede depender de `edge-http` y de **su propio** `{ctx}-application`,
nada más. (Un `apps/api` central, que ve todos los `application`, sigue siendo
válido si se prefiere un solo crate HTTP.)

**`infrastructure/*` es la pieza compartida del anillo driven.** Los adaptadores de
producción viven en infraestructura, también los de las capacidades del kernel (HEX-8). Uno
que no pertenece a ningún contexto, como `StderrFaultReporterAdapter`, va en un crate
`infrastructure-{tecnología}` que solo ve el kernel. No va en el composition root, que cablea
pero no implementa, ni en el `infrastructure` de un contexto, que lo ataría a ese contexto. Tampoco
en `edge/http`: registrar una falla no es transporte, y un borde gRPC usaría el mismo
adaptador. Los tests de arquitectura lo clasifican como `Infrastructure` sin contexto, así que
HEX-1 no le deja ver el `application` de ningún contexto.

**Herencia del workspace.** Cada `Cargo.toml` de capa queda en ~10 líneas:

```toml
[package]
name = "communities-domain"
version.workspace = true
edition.workspace = true
publish.workspace = true

[dependencies]
kernel.workspace = true

[lints]
workspace = true
```

Las versiones de los crates se declaran una sola vez en
`[workspace.dependencies]`, y cada miembro las hereda con `dep.workspace = true`
(puede agregar `features`). Lo exige `rs_1_dependencies_inherit_from_the_workspace`
en cada miembro de `[workspace] members` (contextos legacy y raíz con `[package]`
incluidos), también en `[dev-dependencies]`, `[build-dependencies]` y `[target.'cfg(…)'.*]`.
Los tests de dependencias (HEX-1, HEX-2) resuelven los renombres
(`foo = { package = "axum" }`, también en la raíz): cuenta el paquete, no la clave.

**Sin dependencias entre contextos.** Un contexto no importa el dominio de otro
(p. ej. `AccountId` de `iam` dentro de `communities`): modela su propia vista
(`OwnerId`). Si necesita datos de otro contexto, lo pide por un puerto `Client`.

---

## Traducción de conceptos

| Principio | Rust |
|-----------|------|
| Puerto entrante (HEX-4) | `pub trait CreateCommunityUseCase: Send + Sync { fn execute(&self, command) -> BoxFuture<'_, Result<Response, Failure<Error>>>; }` |
| Handler (HEX-4) | `pub struct CreateCommunityHandler { communities: Arc<dyn CommunityRepository>, … }` con `new(…)`; implementa el `UseCase` |
| Workflow (HEX-4) | `pub struct FollowUpWorkflow { … Arc<dyn Puerto> … }` con `pub async fn run(&self, …) -> Result<T, Failure<FollowUpWorkflowError>>`: un tipo concreto, sin trait, que los handlers reciben como `Arc<FollowUpWorkflow>`. Cada handler hace `.map_err(\|f\| f.map_expected(…))` hacia su contrato. **Aún sin ejemplo en la plantilla:** `communities` tiene un solo caso de uso |
| DTOs del caso de uso | `CreateCommunityCommand`, `CreateCommunityResponse`, `CreateCommunityError`, cada uno en su archivo dentro de `commands/create_community/`, reexportados en `mod.rs` |
| Contrato sin tipos de dominio (HEX-4) | `Response` con `String`/primitivos; `impl From<&Community> for CreateCommunityResponse` |
| Puerto saliente (HEX-5) | `pub trait CommunityRepository: Send + Sync` con métodos que devuelven `BoxFuture<'a, Result<T, Fault>>` |
| Adaptador (HEX-5) | `InMemoryCommunityAdapter`, `PostgresCommunityAdapter`, `NoOpModerationAdapter` |
| Frontera transaccional (HEX-5) | Puerto `UnitOfWork` en `ports/outbound`. **Aún sin ejemplo en la plantilla:** con un único adaptador en memoria no hay transacción que delimitar, y en Rust la firma natural (`fn execute<T>(…)`) es genérica, así que no admite `Arc<dyn UnitOfWork>`. Se diseña con el primer adaptador con transacción real (p. ej. `PostgresUnitOfWorkAdapter` sobre `sqlx::Transaction`) |
| DTOs de puerto saliente (HEX-6) | `ports/outbound/dtos/moderation_payloads.rs`: `ReviewContentRequest` (entrada), `ModerationVerdict` (salida, `Approved` o `Rejected { reason }`) y `ModerationError` (error declarado). Rust no tiene un tipo contenedor: el módulo `{concepto}_payloads` hace de `{Contrato}Payloads`, y `dtos/mod.rs` reexporta sus tipos |
| Transporte (HEX-6) | `CreateCommunityHttpRequest` (`Deserialize`), `CreateCommunityHttpResponse` (`Serialize`) en `{ctx}-api` |
| Identidad autenticada (HEX-1) | El contexto `iam` declara `VerifyAccessTokenUseCase` (en `queries/`) y el puerto `AccessTokenService`, que implementa `JwtAccessTokenAdapter`. Un token inválido es `AccessTokenVerdict::Invalid`, un veredicto y no un error (ERR-3). `IamApi::protect(routes)`, en `iam-api`, es el middleware: lee `Authorization: Bearer …`, ejecuta el caso de uso, inserta `edge_http::AuthenticatedAccount` como `Extension` y, si no hay identidad, responde 401 sin llegar a la ruta. El handler de otro contexto la lee con `Option<Extension<…>>` y responde 401 si falta, por si la ruta quedó sin proteger |
| Agregado inmutable (HEX-7) | Campos privados, getters, comportamiento `fn rename(&self, …) -> Result<Self, NotCommunityOwner>` |
| Eventos de dominio (HEX-7) | `CommunityEvent` (`enum`, `impl kernel::DomainEvent`) en `domain/src/events.rs`. `Community` guarda `events: Vec<CommunityEvent>`: `create` registra `Created`, y `rename` devuelve el estado nuevo con `Renamed` agregado. `take_events(self) -> (Self, Vec<CommunityEvent>)` los separa. El handler guarda el agregado sin eventos y publica con `CommunityEventPublisher::publish(&events)`. Adaptador `InProcessCommunityEventAdapter::new(vec![…])`, en `communities-infrastructure`: cada evento, en orden, a cada suscriptor, y la primera falla corta. Suscriptor de ejemplo: `RecordCommunityHistorySubscriber`, sobre `CommunityHistoryRepository` (`InMemoryCommunityHistoryAdapter`). Contrato del suscriptor: `trait CommunityEventSubscriber { fn on<'a>(&'a self, event: &'a CommunityEvent) -> BoxFuture<'a, Result<(), Fault>>; }`. Doble del publicador: `SpyCommunityEventAdapter`. La batería del repositorio guarda agregados sin eventos pendientes, la forma persistida |
| Crear o reconstituir (HEX-7) | Dos funciones asociadas del agregado: en Rust, los campos privados ya reservan la construcción, así que no hace falta un `…Factory`. `create(…)` aplica lo que solo vale al nacer: el estado inicial, las reglas de alta y el evento inicial (`Account::create` deja la cuenta pendiente de verificación). `restore(…)` rearma el agregado con los value objects ya leídos de la persistencia, en cualquier estado, sin reglas de alta ni eventos. Si un dato persistido ya no pasa su value object, el adaptador lo convierte en `Fault` (dato corrupto, ver Errores). El id llega de `IdGenerator`, nunca de `uuid` en el dominio |
| Value object | Newtype con `new(String) -> Result<Self, Invalid…>`; implementa `kernel::ValueObject` |
| Servicio de dominio (HEX-7) | Tipo sin campos con funciones asociadas: `pub struct PasswordPolicy;` con `pub fn validate(password: &str) -> Result<(), WeakPassword>`. Sin `Arc<dyn …>` ni `BoxFuture`: los datos los carga el handler |
| Composition root (HEX-2) | `apps/server/src/contexts/{ctx}.rs`: construye adaptadores y handlers y devuelve el `{Ctx}Api { … }` armado. `main.rs` solo compone los `Router`. `config.rs` lee el entorno una vez; un secreto obligatorio que falta detiene el arranque, nunca tiene un valor por defecto, y `Config` no deriva `Debug` |
| Capacidades del kernel (HEX-8) | `kernel::Clock`, `kernel::IdGenerator` y `kernel::FaultReporter` (traits). Sin sufijo de rol. Los adaptadores siguen HEX-5 con el nombre completo, y viven en la infraestructura compartida, nunca en un contexto (`hex_8_capability_adapters_are_shared_infrastructure`): `UuidIdGeneratorAdapter` en `infrastructure-uuid`, `StderrFaultReporterAdapter` en `infrastructure-stderr` (registra toda la cadena de `source()`), `SystemClockAdapter` en `infrastructure-system`. `Clock` todavía no lo usa ningún contexto de la plantilla: el composition root lo cablea con el primero que lo necesite. `uuid` y `chrono` nunca en el núcleo. |

---

## Errores (RS-2)

```rust
// kernel
pub struct Fault { /* opaco */ }        // árbol B; no implementa Error a propósito
pub enum Failure<E> {
    Expected(E),        // árbol A
    Unexpected(Fault),  // árbol B
}
```

| Situación | Cómo se expresa |
|-----------|-----------------|
| Hoja compartida (ERR-2) | `pub struct Conflict<R> { pub resource: R }` en `application/src/errors.rs`, genérica sobre el enum del caso de uso. Ejemplo de dos productores: `CreateCommunity` y `CheckCommunitySlugAvailability` comparten `Validation`, cada uno con su enum de campos; el slug ocupado es `Conflict` en el primero y `available: false` en el segundo (el corte de ERR-2) |
| Contrato acotado (ERR-2) | `pub enum CreateCommunityError { Validation(Validation<CreateCommunityField>), Conflict(Conflict<CreateCommunityResource>) }` + `From<Hoja>` por variante. Las variantes del enum **son** la declaración de qué hojas admite. |
| Error de dominio | Solo `Debug` + `Display`; **no implementa `Error`**. Así `?` no lo convierte en `Fault`. Si un dato persistido ya no cumple la regla, es dato corrupto: se convierte a mano y con contexto, `.map_err(\|e\| Fault::new(format!("slug persistido inválido: {e}")))?` |
| Error de dominio → hoja | `.map_err(\|_\| Failure::expected(Validation { field: CreateCommunityField::Slug }))?`. Sin envolver: nunca `FromDomain(InvalidCommunitySlug)`. `CreateCommunityField` y `CreateCommunityResource` son enums cerrados del caso de uso, junto a su `error.rs`, con solo lo que emite; un campo con varios motivos lleva el suyo (`CreateCommunityField::Owner(OwnerRejection)`) |
| Puerto sin errores declarados | `Result<T, Fault>`; en el handler, `.await?` lo convierte en `Failure::Unexpected` |
| Firma que pasa a ser falible (TDD-1) | En el commit de la firma, `.expect("pendiente: propagar el Fault con su test")`: falla fuerte, como el adaptador que antes no podía reportarlo. Nunca `let _ =` ni `.unwrap_or_default()`. El `.await?` llega en el commit siguiente, con `fails_with_unexpected_when_<operación>_fails` |
| Variante nueva del contrato (TDD-1) | Commit 1, el contrato: la variante y su `From`; en el `fold`, `CreateCommunityError::Reserved(_) => unreachable!("pendiente: traducir Reserved con su test")`, inalcanzable porque nada la produce. Commit 2: el test del endpoint con un `StubCreateCommunityUseCase` que devuelve `Reserved` (rojo: el brazo pendiente entra en pánico) y el helper. Commit 3: el test del handler, en rojo por aserción, y la producción. Ningún commit responde un rechazo de negocio con un pánico. Un test que fija comportamiento existente se ve en rojo por mutación anotada en el commit |
| Caso de uso sin árbol A (ERR-1) | `BoxFuture<'_, Result<Response, Fault>>`: sin tipo de error ni `Failure` |
| Puerto con errores declarados (ERR-3) | `Result<T, Failure<{Contrato}Error>>`; el handler traduce con `.map_err(\|f\| f.map_expected(…))`. En la plantilla: `ModerationGateway::review_content` devuelve `Result<ModerationVerdict, Failure<ModerationError>>`, y `CreateCommunityHandler` traduce `Unavailable` a la hoja `DependencyUnavailable` y un `Rejected` a la hoja `ContentRejected` |
| Falla técnica en un adaptador | `?` convierte cualquier `E: Error` en `Fault` (`impl From<E> for Fault`) |
| No encontrado | `find_*` devuelve `Option`; el handler decide si es `NotFound` o `Conflict` |
| Invariante roto / bug | `panic!` o `.expect("invariante: …")`. **`unwrap` está prohibido** (clippy `unwrap_used = "deny"`): no dice qué invariante se rompió. `todo!` y `unimplemented!` también (clippy `todo` y `unimplemented` en deny), **incluso en los tests**: clippy no trae `allow-todo-in-tests`, y un test con `todo!` tampoco está terminado. `dbg!` está prohibido fuera de los tests (`dbg_macro = "deny"`, `allow-dbg-in-tests` en `clippy.toml`: exime las funciones `#[test]` y los módulos `#[cfg(test)]`, no los helpers de `tests/*.rs`). |
| Borde (ERR-4) | `match` exhaustivo, sin brazo comodín (tampoco sobre los enums de campos y recursos): `Expected(e)` → helper por hoja que devuelve `edge_http::Problem` con su `code`; `Unexpected(f)` → `edge_http::unexpected(&f, reporter)`, que reporta y devuelve el 500 genérico como `UnexpectedProblem`: solo admite `.with_code(…)` (en la plantilla, `codes::INTERNAL_ERROR`, el mismo `INTERNAL_ERROR` en todos los contextos y en el de un pánico), nunca un detalle, y solo `unexpected` lo construye, así que no hay 500 sin reporte; después, `.into_response()`; `panic!` → `CatchPanicLayer::custom` (`apps/server/src/panics.rs`), que arma un `Fault` con el mensaje del pánico y responde `unexpected(&fault, reporter).with_code("INTERNAL_ERROR")`: el mismo 500 que el de un `Fault`, y el pánico también queda reportado |
| Código estable para clientes | `Problem::conflict(…).with_code("COMMUNITIES_SLUG_ALREADY_EXISTS")`. Los códigos viven en `{ctx}-api/src/codes.rs`: son vocabulario de transporte. Llevan el prefijo del contexto (`{CTX}_…`), salvo `INTERNAL_ERROR`, el del 500, que es el mismo en todos los contextos y en el de un pánico: el cliente no ramifica por quién falló |

**Por qué `Fault` no implementa `Error`.** Permite el `impl<E: Error> From<E> for Fault`
(mismo truco que `anyhow`), así `?` funciona con `sqlx::Error`, `io::Error`, etc.
dentro de los adaptadores. A la vez, `?` **no** convierte un error de dominio ni en
`Failure<E>` (no existe `From<ErrorDeDominio> for Failure<E>`) ni en `Fault`. Esto
último es así porque los errores de dominio no implementan `Error`, así que el
`impl From<E: Error>` no los alcanza. En los dos casos el compilador obliga a escribir
la traducción. Si alguien agrega `impl Error` a un error de dominio, el `?` hacia
`Fault` vuelve a compilar y el fallo de negocio termina como un 500 genérico. Por eso
un test de arquitectura lo impide (ERR-1), y otro hace lo mismo con los errores de
`application`: hojas, contratos `{Verb}{Noun}Error` y errores de los puertos. El compilador incluso sugiere ese `impl`
como arreglo del E0277.

---

## Async (RS-3)

```rust
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

// Implementación async real
fn save<'a>(&'a self, c: &'a Community) -> BoxFuture<'a, Result<(), Fault>> {
    Box::pin(async move { sqlx::query(…).execute(&self.pool).await?; Ok(()) })
}

// Implementación síncrona (memoria, fakes): sin `async`
fn save<'a>(&'a self, c: &'a Community) -> BoxFuture<'a, Result<(), Fault>> {
    let result = /* … */;
    Box::pin(std::future::ready(result))
}
```

Costo: una asignación por llamada. Si un día se vuelve relevante, se puede pasar a
genéricos en los caminos calientes sin cambiar los principios.

### Adaptador bloqueante

Un adaptador que hace trabajo bloqueante o de CPU (un hasher como Argon2, un driver síncrono)
no lo hace en el executor: lo pasa a `tokio::task::spawn_blocking` dentro de su `BoxFuture`.
`spawn_blocking` pide `'static`, así que se clona lo prestado. Su `JoinError` tiene dos
causas: si la tarea entró en pánico (un invariante roto, RS-2), el pánico se vuelve a lanzar,
como si el trabajo hubiera corrido en línea, y lo atrapa la última red del borde; si se canceló
(el runtime se apaga), es un `Fault` con un mensaje fijo, sin el texto del `JoinError`, que puede
traer datos del trabajo (aquí, de una contraseña). El crate del adaptador depende de `tokio`
(infraestructura, nunca el núcleo), con las features que usa: `rt` para `spawn_blocking`
(ver «Features de `tokio`»):

```rust
// contexts/iam/infrastructure/src/argon2_password_hashing.rs
impl PasswordHashingService for Argon2PasswordHashingAdapter {
    fn hash<'a>(&'a self, password: &'a str) -> BoxFuture<'a, Result<PasswordHash, Fault>> {
        let (password, params) = (password.to_owned(), self.params.clone());
        Box::pin(async move {
            match tokio::task::spawn_blocking(move || hash_with(&params, &password)).await {
                Ok(hashed) => hashed,
                Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
                Err(_) => Err(Fault::new("argon2: tarea bloqueante cancelada")),
            }
        })
    }
}
```

Su batería no corre con `run: block_on`: sin runtime, `spawn_blocking` entra en pánico. Corre
con un runtime de tokio real, en los tests del adaptador:

```rust
fn on_tokio<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("invariante: el runtime de tokio de los tests arranca")
        .block_on(future)
}

iam_application::password_hashing_service_contract! {
    new_adapter: Argon2PasswordHashingAdapter::for_tests(),
    run: on_tokio,
}
```

La plantilla compila la misma forma (el `match`, como helper `blocking`) en
`contexts/communities/infrastructure/tests/blocking_adapter.rs`, con el adaptador en memoria
como trabajo bloqueante: la batería de `CommunityRepository` corre con `run: on_tokio`, un test
fija que con `block_on` entra en pánico por falta de runtime, y otro que un pánico del trabajo
no se convierte en `Fault`.

---

## Tests por capa (TDD-2)

| Capa | Cómo | Dónde |
|------|------|-------|
| Kernel / dominio | `#[test]` puro | `#[cfg(test)] mod tests` en el mismo archivo |
| Caso de uso | `CreateCommunityHandler::new(Arc::new(FakeCommunityAdapter::empty()), …)` + `block_on` | `handler.rs` |
| Contrato del puerto | `community_repository_contract! { new_adapter: …, run: … }` y `moderation_gateway_contract! { new_adapter: \|scenario\| …, run: …, approves: …, rejects: …, unavailable: … }` contra el doble y contra cada adaptador | `application/src/testing.rs` (doble) y el archivo de cada adaptador |
| Adaptador | La batería de contrato, más lo propio de su tecnología (contra la base real, levantada como servicio: «Persistencia») | crate de infraestructura |
| Transporte | `{Ctx}Api { … }.protected().oneshot(request)` con un `Stub{Verb}{Noun}UseCase` (o `Spy…` si el test afirma lo que recibió); la identidad se inyecta con `request.extension(AuthenticatedAccount { … })` | `contexts/{ctx}/api/tests/` |
| Arquitectura | `cargo test -p architecture` | `tools/architecture/tests/` |

- **Dobles** en `application/src/testing.rs`, compilados con `cfg(any(test, feature = "testing"))`.
  Otras capas los usan con `[dev-dependencies] {ctx}-application = { workspace = true, features = ["testing"] }`.
  Viven en `application` porque sus tests no ven `infrastructure` (HEX-1).
- **Todos los dobles** se nombran `{Prefijo}{Concepto}Adapter`, con un prefijo de la lista
  cerrada de TDD-2: `Fake` (con estado), `Fixed` o `Stub` (respuesta fija) y `Spy` (registra
  llamadas). Vale también para los locales a un archivo de test: `FakeCommunityAdapter`,
  `FixedIdGeneratorAdapter` y `SpyFaultReporterAdapter` (en `edge/http` y en los tests de `api`).
  Los dobles de puertos entrantes llevan el prefijo más el nombre del puerto, sin `Adapter`:
  `StubCreateCommunityUseCase` en `communities-api`, `SpyVerifyAccessTokenUseCase` en `iam-api`
  y `SpyCommunityEventSubscriber` en el despachador (`tdd_2_inbound_doubles_*`).
  `hex_5_adapters_*` recorre `src/` y `tests/` de todos los crates. Es de test todo `tests/`,
  lo que está bajo un `cfg` que menciona `test` (incluido `testing`) y lo que está dentro de
  una función `#[test]`.
- **Fallas por operación.** `FakeCommunityAdapter::failing()` hace fallar todas las operaciones;
  `FakeCommunityAdapter::empty().failing_on(CommunityOperation::Save)`, solo esa, y las demás
  siguen el contrato (`CommunityOperation` es un `enum` con una variante por método del puerto).
  `CreateCommunityHandler` llama a `find_by_slug` y después a `save`: con `failing()` el test
  nunca llega a `save`. Cada llamada a un puerto que puede fallar tiene su
  `fails_with_unexpected_when_<operación>_fails` (TDD-2); `SpyCommunityEventAdapter::failing()`
  cubre `publish`. Un caso de uso que llama a una sola operación del puerto
  (`RecordCommunityHistorySubscriber` solo llama a `append`) no necesita `failing_on`.
- **`InMemoryCommunityAdapter`** es un adaptador de producción (correr sin base de datos), no un
  doble. Pasa la misma batería que el fake.
- **`block_on`** del módulo `testing`: ejecutor mínimo con `std` (`Waker::noop`). Solo para
  futures que resuelven de inmediato (fakes); el núcleo no necesita `tokio` ni siquiera en
  tests, y `hex_2_core_*` lo impide (TDD-2).
- Los tests de caso de uso afirman con `matches!(result, Err(Failure::Expected(…)))`.

### Baterías de contrato

Cada puerto saliente tiene una en `application/src/testing/contracts/{puerto}.rs`, y cada
adaptador o doble la corre (`tests/contracts.rs::tdd_2_*`). Cada caso
es una `pub async fn {caso}<R: Puerto>(new_adapter: impl Fn() -> R)`; la de un puerto que
puede tener un adaptador con IO real recibe una fábrica asíncrona
(`new_adapter: impl Fn() -> F`, con `F: Future<Output = R>`), como
`community_repository_contract!` y `community_history_repository_contract!`, así que su
`new_adapter` puede esperar y acepta `attributes`. La macro
`{puerto}_contract!` (exportada en la raíz del crate) genera un `#[test]` por caso, dentro de
un módulo `{puerto}_contract`:

```rust
// application/src/testing.rs: el doble
crate::community_repository_contract! {
    new_adapter: FakeCommunityAdapter::empty(),
    run: block_on,
}

// infrastructure/src/in_memory_community.rs: el adaptador en memoria
communities_application::community_repository_contract! {
    new_adapter: InMemoryCommunityAdapter::default(),
    run: block_on,
}

// infrastructure-postgres/tests/contract.rs: el `run` de un adaptador con IO real.
// `run` se llama desde varios hilos a la vez (el caso concurrente): entra a un
// runtime compartido de varios hilos, el mismo en el que vive el pool.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    static RUNTIME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("invariante: el runtime de tokio de los tests arranca")
        })
        .block_on(future)
}
```

La invocación de un adaptador contra una base real (fábrica asíncrona, una base por caso,
`attributes: [ignore = …]`) está en «Persistencia», «Pruebas contra la base real».

**Unicidad (PER-3).** Un puerto con una clave única separa el alta de la
actualización. El alta (`insert`) responde un DTO por concepto
(`CommunityInsertion::{Inserted, SlugTaken}`, en `ports/outbound/dtos/`): que el slug ya
exista es éxito del puerto, porque el almacén respondió (ERR-3). Un id repetido no lo es: es
el generador roto, como una clave primaria violada, y responde `Fault`. `save` solo actualiza:
con un id desconocido no crea nada, y no cambia el slug. La batería tiene un caso por
respuesta, los de `save`, y uno de altas concurrentes: 20 rondas de 8 hilos reales
(`std::thread::scope`) que una barrera suelta a la vez, cada uno con su `run`, y el slug
queda del ganador. El adaptador en memoria compara y guarda bajo el mismo bloqueo; uno con
base de datos traduce la violación del índice único a `SlugTaken`, nunca a `Fault`.
`new_adapter` se evalúa siempre dentro de `run`, así que un adaptador con IO real crea su
pool en su runtime. Con una base compartida, cada test necesita su propio esquema o base: los
casos corren en paralelo y repiten slugs. `blocking_adapter.rs` crea un runtime por llamada
porque su estado no depende del runtime; uno con pool usa el compartido. El handler puede leer antes (`find_by_slug`) para fallar rápido, pero el
conflicto que vale es el de `insert`: el doble `FakeCommunityAdapter::stale_reads()` simula
la carrera entre la lectura y el alta.

- **Por qué `async` sin ejecutor.** `block_on` solo sirve para futures que resuelven de
  inmediato, y un adaptador con IO necesita un runtime real. La batería no elige: cada caller
  pasa su `run`. `application` sigue sin `tokio` (HEX-2). `infrastructure` puede declararlo
  como dev-dependency, con `rt` (y lo que use su E/S, como `net` o `time`).
- **Por qué una macro.** Genera un test por caso, así un fallo nombra el caso y el resto sigue
  corriendo. Además, un caso nuevo corre contra todas las implementaciones sin tocarlas.
- **Por qué una fábrica.** Cada caso empieza con un adaptador vacío. Si el puerto declara
  errores (ERR-3), la fábrica recibe el escenario que los provoca
  (`new_adapter: impl Fn(Scenario) -> R`, con una variante de `Scenario` por resultado,
  incluida una por error declarado), y la batería tiene un caso por variante.

**Puerto con errores declarados.** `testing/contracts/moderation_gateway.rs` define
`Scenario { Approves, Rejects, Unavailable }` y un caso por cada uno. `scenario_of` hace un
`match` exhaustivo sobre `ModerationError`: una variante nueva no compila sin su escenario. La
macro exige un campo por caso, `supported` o `unsupported("motivo")`:

```rust
// application/src/testing.rs: el doble produce los tres escenarios
crate::moderation_gateway_contract! {
    new_adapter: FakeModerationAdapter::new,
    run: block_on,
    approves: supported,
    rejects: supported,
    unavailable: supported,
}

// infrastructure/src/no_op_moderation.rs: el NoOp solo aprueba
communities_application::moderation_gateway_contract! {
    new_adapter: |_| NoOpModerationAdapter,
    run: block_on,
    approves: supported,
    rejects: unsupported("NoOp aprueba todo: no consulta un servicio que pueda rechazar"),
    unavailable: unsupported("NoOp no hace E/S: no hay servicio que pueda no responder"),
}
```

- **Por qué todos los campos son obligatorios.** Un adaptador que no puede producir un
  escenario lo declara en su invocación, con el motivo, y nunca se salta un caso en silencio:
  omitir un campo no compila. Por lo mismo, un caso nuevo en la batería obliga a cada adaptador
  a decidir.
- **Qué genera `unsupported`.** El caso queda como `#[ignore = "motivo"]`: `cargo test` lo
  muestra como `ignored, motivo`, y `--include-ignored` lo corre y muestra por qué no pasa.
  Un `supported` que el adaptador no cumple falla como cualquier caso.

**Puerto sin errores declarados cuyo resultado depende de la entrada.** Con un verificador
de tokens, el escenario no lo fija la fábrica sino el token. `access_token_service_contract!`
recibe, además de `new_adapter`, un `issue: |adapter, subject| …` que emite un token válido
con la misma clave. Los casos lo usan para el válido y para el alterado. El doble emite tokens
propios (`FakeAccessTokenAdapter::issue`); el adaptador JWT los firma con `jsonwebtoken` en su
test. Lo propio de la tecnología (vencido, otra clave) va en el test del adaptador, no en la
batería.

**Puerto nuevo:**

1. Escribe `testing/contracts/{puerto}.rs`, con un caso por comportamiento del que dependan
   los handlers y uno por variante de error declarada. Agrega su macro y el `pub mod`.
2. Invoca la macro en `testing.rs`, contra el doble, y ve los casos en rojo.
3. Implementa el doble hasta que pasen. Después, cada adaptador invoca la macro en su archivo.

- En crates de test de integración, `#![allow(clippy::unwrap_used)]` al inicio del archivo. Lo
  mismo con `clippy::dbg_macro` si un helper (una función sin `#[test]`) usa `dbg!`:
  `allow-dbg-in-tests` solo exime las funciones `#[test]` y los módulos `#[cfg(test)]`.

**Puerto todavía síncrono (adopción).** En una adopción, un puerto puede seguir devolviendo
`Result<T, Fault>` sin `BoxFuture` hasta su *rebanada de asincronía*: la rebanada del plan de
adopción que lo pasa a `BoxFuture`. Es una desviación de RS-3 y se registra como tal en el
inventario de `docs/harness-adoption.md`; `rs_3_ports_return_box_future_with_a_single_lifetime`
la reporta, así que también tiene su entrada en `baseline.txt`, que la rebanada de asincronía
borra. Su batería nace igual con la forma final: casos
`pub async fn`, helpers `async fn` y macro con `run`, invocada con `run: block_on`. Las
llamadas al puerto, en los helpers, van sin `.await`:

```rust
// testing/contracts/community_repository.rs, con el puerto síncrono
#![expect(
    clippy::unused_async,
    reason = "puerto todavía síncrono: se quita en su rebanada de asincronía"
)]

async fn save(adapter: &impl CommunityRepository, community: &Community) {
    adapter
        .save(community)
        .expect("contrato: save no falla con el adaptador sano");
}

pub async fn finds_a_saved_community_by_slug<R: CommunityRepository>(new_adapter: impl Fn() -> R) {
    let adapter = new_adapter();
    let saved = community("c-1", "rust-chile");
    save(&adapter, &saved).await;
    // …
}
```

Cuando el puerto pase a `BoxFuture`, cambian los helpers (cada llamada al puerto gana su
`.await`) y desaparece el `#![expect]`. Mientras algún `async fn` no espere nada, el `expect`
se cumple con el clippy por defecto. Cuando ya no queda ninguno, `unfulfilled_lint_expectations`
falla con `-D warnings` y obliga a borrarlo. La macro y las invocaciones del doble y de los
adaptadores que resuelven de inmediato (en memoria) no cambian. Un adaptador con E/S que hoy
bloquea pasa con `run: block_on`; en la rebanada de asincronía cambia a un runtime real (la
forma con `tokio` de arriba). Antes no: si el adaptador síncrono usa por dentro un runtime de
`tokio`, un `run` de `tokio` alrededor entra en pánico (no se puede iniciar un runtime dentro de
otro). Una batería síncrona sin `run` obliga a reescribir, en esa rebanada, los casos, la macro y
cada invocación.

---

## Persistencia (PER-1…PER-4)

La decisión de qué base usa cada contexto la toma la skill `persistence-decision` y queda en
un ADR (`docs/adr/`, PER-1). Esta sección dice cómo se implementa en Rust. La plantilla trae
el ejemplo de Postgres completo: `contexts/communities/infrastructure-postgres`
(`PostgresCommunityAdapter`, su migración y su batería contra contenedor), su ADR
(`docs/adr/0001-persistencia-communities.md`), la selección por configuración en
`apps/server` y el job `rust-containers` del CI. Mongo, los puentes y la outbox son guía:
los nombres de esos ejemplos no existen en la plantilla.

### Un crate por tecnología y contexto (PER-4)

```
contexts/communities/
├── infrastructure/            InMemoryCommunityAdapter, NoOpModerationAdapter… Sin drivers
├── infrastructure-postgres/   PostgresCommunityAdapter, migrations/, su batería contra contenedor
└── infrastructure-mongo/      (si un ADR lo decide) MongoCommunityAdapter
```

```toml
# contexts/communities/infrastructure-postgres/Cargo.toml
[package]
name = "communities-infrastructure-postgres"
version.workspace = true
edition.workspace = true
publish.workspace = true

# Adaptadores de `communities` sobre PostgreSQL (PER-4): el único crate del
# contexto que compila el driver. Su ADR: docs/adr/0001-persistencia-communities.md.
[dependencies]
kernel.workspace = true
communities-domain.workspace = true
communities-application.workspace = true
sqlx.workspace = true

[dev-dependencies]
communities-application = { workspace = true, features = ["testing"] }
tokio = { workspace = true, features = ["rt-multi-thread", "sync"] }

[lints]
workspace = true

# Cargo.toml (raíz): las features, una vez
# sqlx = { version = "0.8", default-features = false, features = ["postgres", "runtime-tokio", "migrate", "macros"] }
```

El dominio, `application`, sus tests y el adaptador en memoria no compilan el driver:
`cargo test -p communities-application` no lo toca. `per_4_*` impide declarar un driver (o
`testcontainers`) fuera de un `infrastructure-{tecnología}`, también en `apps/server`, y
`per_1_*` exige el ADR de persistencia de cada uno que declara un driver.

**El adaptador en memoria se queda.** Es el de desarrollo local sin base y el de los tests
HTTP (`api/tests`, `apps/server`). Los `Fake…Adapter` de `application::testing` siguen
siendo los dobles de los tests unitarios: no se reemplazan por el adaptador en memoria ni por
uno real. Los tres pasan la misma batería de contrato.

### Selección por configuración (composition root)

El composition root elige el adaptador de cada contexto por configuración y no nombra tipos
del driver: el crate de la tecnología expone cómo conectarse.

```rust
// apps/server/src/config.rs: obligatoria y sin valor por defecto, como JWT_SECRET,
// para que producción no termine en memoria sin que nadie lo note. Sin `Debug`: la URL
// lleva la credencial de la base (ERR-4); sus tests afirman con `matches!`.
pub enum Store {
    Memory,
    Postgres { url: String },
}
// COMMUNITIES_STORE=memory | postgres; con postgres, COMMUNITIES_DATABASE_URL obligatoria.

// apps/server/src/contexts/communities.rs: `api(&config.communities_store, faults).await`
let repository: Arc<dyn CommunityRepository> = match store {
    Store::Memory => Arc::new(InMemoryCommunityAdapter::default()),
    Store::Postgres { url } => Arc::new(PostgresCommunityAdapter::connect(url).await?),
};
```

`PostgresCommunityAdapter::connect` abre el pool y corre las migraciones pendientes. Un error
de arranque no es una falla de una petición: `main` lo informa por `stderr` y termina, como un
`ConfigError` (`FaultReporter` es del manejador global del árbol B). Una variable por
contexto: dos contextos pueden usar bases distintas, o la misma base con un esquema cada uno.
Con un esquema por contexto, cada URL fija su `search_path`
(`…?options=-c%20search_path%3Dcommunities`) y el esquema existe antes de migrar: si no,
`sqlx::migrate!` crea su tabla `_sqlx_migrations` en `public`, compartida, y el migrador del
segundo contexto falla al ver versiones que no conoce.

### Pruebas contra la base real

La batería de contrato del puerto (con su caso concurrente, PER-3) corre también contra la
base real, sin volver lento el `cargo test` normal. La base la levanta quien corre los
tests, como un servicio, y su URL llega en `TEST_DATABASE_URL`:

```rust
// infrastructure-postgres/tests/contract.rs
communities_application::community_repository_contract! {
    new_adapter: PostgresCommunityAdapter::connect(&fresh_database().await).await
        .expect("invariante: la base de prueba arranca"),
    run: on_runtime,
    attributes: [ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"],
}
```

```sh
docker run --rm -d --name communities-test-db -p 5432:5432 \
  -e POSTGRES_PASSWORD=postgres postgres:16-alpine
until docker exec communities-test-db pg_isready -q -U postgres; do sleep 1; done
TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432 \
  cargo test -p communities-infrastructure-postgres -- --ignored
docker stop communities-test-db
```

- `attributes: [ignore = …]`: `cargo test` informa la batería como ignorada (nunca la
  salta en silencio) y el job `rust-containers` del CI la corre con `-- --ignored` en
  cada crate `*-infrastructure-*`, con Postgres como servicio del job. En local, el mismo
  comando con la base levantada. Sin `TEST_DATABASE_URL`, cada test falla diciendo cómo
  levantarla. Solo en esos
  crates: en el resto, `#[ignore]` también marca los escenarios que un adaptador no puede
  producir (los de `NoOpModerationAdapter`, ERR-3), que no se corren.
- `new_adapter` se evalúa dentro de `run`, así que puede ser `async` y crear el pool en su
  runtime; `on_runtime` es el runtime compartido de varios hilos de «Baterías de
  contrato», porque el caso concurrente llama a `run` desde varios hilos.
- **Aislamiento.** Los tests corren en paralelo y repiten slugs: cada `new_adapter` crea
  una base nueva (`fresh_database`: `CREATE DATABASE communities_test_{segundos}_{pid}_{n}`),
  o un esquema propio. Nunca una base compartida entre casos.
- **La base de prueba** (`tests/common/mod.rs`): la versión que se despliega
  (`postgres:16-alpine`), con un ciclo de vida explícito: quien la levanta, la baja (en el
  CI, el servicio del job). No se usa testcontainers: su contenedor vive en un `static`
  que Rust nunca destruye, así que dejaría uno corriendo por corrida, y reutilizarlo
  depende de una feature experimental (1.5.0 lo hacía). Al primer uso de cada proceso se
  borran las bases de más de una hora con exactamente la forma de las de prueba (prefijo
  propio y tres números): una base ajena del mismo servidor no se toca. Aun así, la URL
  debería ser un servidor solo para pruebas. El job del CI falla si falta la variable o si
  ningún test ignorado de un crate de tecnología corre.
- Lo propio de la tecnología que la batería no cubre va en tests del mismo crate, también
  ignorados: en la plantilla, `tests/corrupt_data.rs` (una fila que ya no pasa sus value
  objects es `Fault`, sin el valor en el detalle). El índice que se traduce a `SlugTaken`
  ya lo fija la batería (`insert_with_a_taken_slug_is_slug_taken` e
  `insert_with_an_existing_id_is_a_fault`).

### Postgres

- **Migraciones versionadas** en `infrastructure-postgres/migrations/`,
  `{AAAAMMDDHHMMSS}_{qué}.sql`, embebidas con `sqlx::migrate!()` y aplicadas por `connect`.
  Una migración aplicada no se edita: se agrega otra. Cada contexto tiene las suyas, y
  ninguna crea una clave foránea hacia una tabla de otro contexto (PER-2).
- **Queries comprobadas en ejecución** (`sqlx::query_as` hacia una fila privada,
  `CommunityRow`, con su `FromRow` escrito a mano), no en compilación. La batería ejecuta cada query contra la
  base real en el CI, así que una columna mal escrita falla igual; y el modo de
  compilación (`query!`) pide una base al compilar o mantener `.sqlx/` con
  `cargo sqlx prepare`, un paso que se desincroniza y que `cargo check -p <crate>` sin red no
  admite. Disparador para cambiar a `query!` con modo offline (`SQLX_OFFLINE=true` y
  `cargo sqlx prepare --check` en el CI): queries que la batería no ejecuta, como reportes.
- **De la fila al agregado** con `Community::restore(…)` (HEX-7), con los value objects
  construidos desde las columnas; un dato que ya no pasa su value object es `Fault` (dato
  corrupto).
- **Unicidad (PER-3).** Un índice único por clave de negocio, con nombre propio
  (`communities_slug_key`). `insert` traduce la violación de **ese** índice
  (`sqlx::Error::Database(e)` con `e.is_unique_violation()` y su `constraint()`) a
  `SlugTaken`; la de la clave primaria, o cualquier otra, es `Fault`.
- **Transacciones** de más de un agregado: el puerto `UnitOfWork` (HEX-5), con
  `PostgresUnitOfWorkAdapter` sobre `sqlx::Transaction`. Se diseña con el primer caso de
  uso que lo necesite.

### Mongo

- **Índices únicos creados al arrancar**, de forma idempotente (`create_index` con
  `IndexOptions::builder().unique(true).name("communities_slug_key")`) dentro de
  `MongoCommunityAdapter::connect`. Sin el índice no hay garantía: la batería lo detecta.
- **Unicidad (PER-3).** El error de clave duplicada (código `11000`) del índice del slug es
  `SlugTaken`; el de `_id`, `Fault`. El código solo no los distingue: el adaptador mira qué
  índice chocó (su nombre, que el servidor incluye en el mensaje del error de escritura, o
  `keyPattern` si viene), y la batería lo fija con `insert_with_a_taken_slug_is_slug_taken`
  e `insert_with_an_existing_id_is_a_fault`. "11000 ⇒ `SlugTaken`" rompe el segundo.
- **Documentos** con un struct privado `serde` (`CommunityDocument`, `_id` = el id del
  agregado), nunca el agregado serializado: el dominio no conoce `serde` (HEX-2).
- **Replica set de un nodo** solo si hay transacciones de varios documentos (un
  `UnitOfWork`) o una outbox leída con change streams: en producción y en el contenedor de
  prueba (`--replSet rs0` y `rs.initiate()` al levantarlo, con `directConnection=true` en la
  URL o un host alcanzable en la configuración del set). Sin eso, un nodo suelto basta.

### Consultas entre contextos: puentes (PER-2)

Un contexto que necesita datos de otro declara un puerto `Client` en su `application`, en su
propio lenguaje, y lo implementa un **puente**, la capa anticorrupción del consumidor:

```
contexts/communities/application/src/ports/outbound/owner_profile_client.rs
    pub trait OwnerProfileClient: Send + Sync {
        fn find<'a>(&'a self, owner: &'a OwnerId)
            -> BoxFuture<'a, Result<Option<OwnerProfile>, Fault>>;
    }
bridges/communities-iam/             → kernel, communities-domain, communities-application, iam-application
    src/owner_profile.rs             InProcessOwnerProfileAdapter
```

```rust
/// Traduce el perfil de cuenta de `iam` al dueño de `communities`.
pub struct InProcessOwnerProfileAdapter {
    accounts: Arc<dyn GetAccountProfileUseCase>,
}

impl OwnerProfileClient for InProcessOwnerProfileAdapter {
    fn find<'a>(&'a self, owner: &'a OwnerId)
        -> BoxFuture<'a, Result<Option<OwnerProfile>, Fault>> {
        Box::pin(async move {
            let query = GetAccountProfileQuery { account_id: owner.as_str().to_string() };
            match self.accounts.execute(query).await {
                Ok(profile) => Ok(Some(OwnerProfile { display_name: profile.display_name })),
                Err(Failure::Expected(GetAccountProfileError::NotFound(_))) => Ok(None),
                Err(Failure::Unexpected(fault)) => Err(fault),
            }
        })
    }
}
```

- Del proveedor, el puente solo usa el contrato del caso de uso (`UseCase`, `Query`,
  `Response`, `Error`). Que no dependa de su dominio ni de su infraestructura lo verifican
  `hex_1_*` y `per_2_*` (dependencias de crate); que no nombre sus puertos salientes ni su
  `Handler` (ni `workflows`, `testing`, `subscribers`), que sí están en el `application` que
  declara, lo verifica `per_2_bridges_use_only_the_provider_use_case`: una lista permitida
  sobre las rutas desde `{proveedor}_application`, con prefijos importados y globs. Un alias
  del crate no se sigue. Del consumidor ve lo mismo que su infraestructura: el puerto y
  su dominio (`OwnerId`). Ningún contexto depende del otro.
- Corre la batería del puerto `Client` del consumidor con un doble del caso de uso del
  proveedor (`StubGetAccountProfileUseCase` de `iam_application::testing`).
- El composition root lo cablea: `bridges/*` entra en `members` con el primer puente.
- Si el proveedor pasa a ser otro servicio, el puente se reemplaza por un
  `HttpOwnerProfileAdapter` en la infraestructura del consumidor; el puerto, el handler y
  sus tests no cambian.

### Operaciones entre contextos: eventos, outbox y consumidores idempotentes

Solo como guía: se implementa con el primer flujo que lo necesite (la decisión abierta de
`core/principles/persistence.md`, dónde vive el contrato del evento de integración, se
cierra entonces).

- El handler sigue como hoy (HEX-7): guarda el agregado sin eventos y publica por
  `{Concepto}EventPublisher`. Lo que cambia es el adaptador del publicador: uno de outbox
  (`PostgresOutboxCommunityEventAdapter`, por ejemplo) escribe la fila en la tabla
  `outbox` de **su** base dentro del mismo `UnitOfWork` que el guardado. El `Repository`
  nunca persiste eventos. Un relay publica lo pendiente y lo marca enviado: entrega al
  menos una vez.
- Con varias bases, cada contexto tiene su outbox en la suya; nunca una outbox compartida.
- El consumidor es **idempotente**: registra el id del evento en su propia base
  (`processed_events`, clave primaria) en la misma transacción que su efecto, y un evento
  repetido no hace nada.
- Hasta entonces, los eventos se despachan en el proceso (`InProcessCommunityEventAdapter`)
  a los suscriptores del mismo contexto (HEX-7).

---

## Enforcement (RS-4, VER-1)

| Regla | Mecanismo | Falla en |
|-------|-----------|----------|
| HEX-1 dependencias hacia adentro, `api` solo ve el `application` de su contexto y `edge`, sin cruces entre contextos | `tests/dependencies.rs::hex_1_*` (lee los `Cargo.toml`) + Cargo | `cargo test` |
| HEX-1 adaptador driving: `api` (y `infrastructure/http` en legacy) no nombra el dominio ni `ports::outbound`, ni en `use` (también por un módulo padre importado o un glob) ni en rutas del código. En legacy, Cargo no lo impide porque comparten crate. Tampoco el dominio ni los puertos salientes de otro contexto legacy (`iam::domain::…`), desde cualquier `api`, con el nombre que le da el código (la clave renombrada o el `[lib] name`): con el crate declarado, Cargo lo permite, y `hex_1_dependencies_*` lo cuenta por manifiesto. Un `api` central ve todos los contextos. No lee dentro de macros | `tests/naming.rs::hex_1_driving_adapters_see_only_use_cases` (`syn`) | `cargo test` |
| HEX-2 núcleo solo con `std` + kernel; TDD-2 sus tests tampoco usan runtime ni framework (lee también `[dev-dependencies]`) | `tests/dependencies.rs::hex_2_core_*` | `cargo test` |
| HEX-2 el código de kernel, domain y application no nombra un crate externo: `use` (también en grupo o con alias), `extern crate`, o el primer segmento de una ruta, también dentro de macros, de `derive(…)` y de `cfg_attr(…)`. Lo local (módulos e ítems del archivo, lo importado de `crate`, `self` o `super`) y los crates del workspace, también renombrados, no cuentan. Clave por archivo, una violación por crate: con el paquete ya en la línea base, un `use` nuevo en otro archivo falla. Lee `src/` y `tests/` de cada capa; no lee `build.rs`, `benches/` ni `examples/`, ni el `tests/` de un contexto legacy, que no es de una capa | `tests/dependencies.rs::hex_2_core_imports_*` (`syn`) | `cargo test` |
| PER-4 drivers de base, pools, migradores y contenedores de prueba, por familia (`sqlx*`, `diesel*`, `sea-orm*`, `*postgres`, `mongodb`, `redis`, `rusqlite`, `testcontainers*`…) y por paquete real, solo en `contexts/{ctx}/infrastructure-{tecnología}`, en cualquier sección del manifiesto (también `[target.…]`): ni la infraestructura en memoria, ni la compartida, ni el composition root, ni un miembro sin capa (`tools/*`, `xtask`). En un contexto legacy, una violación por manifiesto | `tests/persistence.rs::per_4_database_drivers_only_in_technology_infrastructure` (`toml`) | `cargo test` |
| PER-2 las migraciones (todo `*.sql` bajo `migrations/`, a cualquier profundidad: también el `up.sql` de diesel) de cada `contexts/{ctx}/infrastructure-{tecnología}` solo referencian (`REFERENCES t`) tablas que crean (`CREATE [UNLOGGED\|TEMP] TABLE [IF NOT EXISTS] t`) las migraciones de ese mismo crate. Lee el SQL por palabras, sin comentarios `--` ni `/* */`, sin comillas, en minúsculas y comparando el último segmento (`public.accounts` = `accounts`). Un `REFERENCES` dentro de un string cuenta igual. Migraciones fuera de `migrations/` no se leen | `tests/persistence.rs::per_2_migrations_reference_only_their_own_tables` | `cargo test` |
| PER-2 un puente, fuera del código de test, nombra de `{proveedor}_application` solo `ports::inbound`, `commands`/`queries` (sin un `…Handler`) y `errors`; `ports::outbound`, un `Handler`, `workflows`, `testing`, `subscribers` o cualquier otro módulo es una violación. En `use` y en el código, con los prefijos importados (`use x::ports;`) y los globs resueltos. Un alias del crate (`use iam_application as iam;`) no se sigue | `tests/naming.rs::per_2_bridges_use_only_the_provider_use_case` (`syn`) | `cargo test` |
| PER-3 la batería de un puerto saliente con un método `insert` tiene un caso de alta duplicada (`taken`, `already_exists` o `duplicate` en el nombre) y uno de altas concurrentes (`concurrent`). Cuentan los `pub fn` de primer nivel (los casos) y los `#[test]` que genera la macro; un helper privado no. Una batería que falta la reporta `tdd_2_outbound_ports_have_a_contract_battery` | `tests/contracts.rs::per_3_insert_batteries_cover_duplicates_and_concurrency` (`syn` + tokens) | `cargo test` |
| PER-1 cada `contexts/{ctx}/infrastructure-{tecnología}` que declara un driver tiene en `docs/adr/` un ADR vigente (ni `Reemplazado` ni con `Reemplazado por`) con `Tema` exactamente `persistencia`, `` `{ctx}` `` en `Contextos`, la tecnología en «Decisión» (`postgres` en «PostgreSQL»), y filas que no son de la plantilla en «Alternativas consideradas» y en «Disparadores de reevaluación». Un crate de tecnología sin driver (un gateway) no lo necesita. Que el razonamiento sea bueno lo revisa el revisor | `tests/persistence.rs::per_1_persistence_crates_have_an_adr` | `cargo test` |
| PER-2 un puente `bridges/{consumidor}-{proveedor}` depende del kernel, del `application` de sus dos contextos y del `domain` de su consumidor, nada más (nunca del dominio del proveedor), y solo el composition root depende de él; un nombre que no forma exactamente un par de contextos hace fallar la clasificación. Su adaptador se llama `InProcess{Concepto}Adapter` (HEX-5) | `tests/dependencies.rs::hex_1_dependencies_point_inward`, `tests/dependencies.rs::per_2_bridges_see_only_their_two_applications`, `tests/persistence.rs::per_2_a_bridge_names_two_existing_contexts`, `tests/naming.rs::hex_5_adapters_are_checked_in_bridges` | `cargo test` |
| HEX-2 frameworks de servidor solo en `api`, `edge` y bootstrap | `tests/dependencies.rs::hex_2_server_*` | `cargo test` |
| HEX-3 `domain` no ve `application` | Cargo (no está declarado) + `hex_1_*` | compilación |
| HEX-3 `domain` no declara puertos: no nombra `BoxFuture`, `Fault` ni `Failure` del kernel (por ruta, por nombre importado o con alias, también dentro de macros; `use kernel::*` falla porque no se puede verificar). El criterio es semántico, no de nombres: un puerto implica E/S | `tests/ports.rs::hex_3_*` (`syn` + tokens) | `cargo test` |
| HEX-4 `UseCase` de un solo `execute`; implementaciones `*Handler`; `api` nunca nombra un `*Handler` | `tests/naming.rs::hex_4_*` (`syn`) | `cargo test` |
| TDD-2 dobles de puertos entrantes `{Fake\|Fixed\|Stub\|Spy}{Puerto}`, en código de test de todos los crates | `tests/naming.rs::tdd_2_inbound_doubles_are_named_by_prefix_and_port` (`syn`) | `cargo test` |
| TDD-2 baterías: cada trait de `application/ports/outbound` (fuera de `dtos/`, o en `ports/outbound.rs`) tiene `testing/contracts/{puerto}.rs` con `macro_rules! {puerto}_contract`; el crate de cada adaptador o doble de un puerto saliente (en `src/` o `tests/`, también dentro de funciones y con alias de `use … as`) invoca `{puerto}_contract!`; cada doble (`Fake`, `Fixed`, `Stub`, `Spy`) de un puerto que puede fallar (un método nombra `Fault` o `Failure`) tiene `failing()`. Las delegaciones genéricas (`impl<T: P> P for Arc<T>`) no cuentan. En legacy, los `tests/` del crate no se leen. Que el handler tenga su `fails_with_unexpected_when_…` por llamada lo revisa el revisor | `tests/contracts.rs::tdd_2_*` (`syn`) | `cargo test` |
| TDD-2 `testing` solo en tests: la feature `testing` de un crate del workspace (la de un crate externo no cuenta) no se activa en `[workspace.dependencies]` de la raíz (cada miembro la heredaría, también en `[dependencies]`); en cada miembro, una dependencia con `features = ["testing"]` va en `[dev-dependencies]` (también las de `[target.…]`), y solo la feature `testing` reenvía `testing` u `otro/testing` (`default = ["testing"]` no). Una dependencia `optional` que solo `testing` activa no se admite en `[dependencies]`: va en `[dev-dependencies]`. Cada `mod testing` de `src/` lleva `#[cfg(test)]`, `#[cfg(feature = "testing")]` o `#[cfg(any(test, feature = "testing"))]`; uno dentro de un módulo en línea con ese `cfg` ya está cubierto (dentro de un `mod x;` de archivo, no: el archivo no se sigue). Va por nombre: `#[path = "testing.rs"] mod doubles;` no se detecta | `tests/contracts.rs::tdd_2_testing_feature_only_in_dev_dependencies`, `tests/contracts.rs::tdd_2_testing_modules_are_gated` (`toml`, `syn`) | `cargo test` |
| HEX-4 puerto entrante: `*UseCase` con solo `execute`, o `*EventSubscriber` con solo `on`; implementaciones `*Subscriber` (no `*EventSubscriber`) en `application/src/subscribers/`, sin implementar un `UseCase`. El `EventSubscriber` puede recibir el evento de dominio | `tests/naming.rs::hex_4_inbound_ports_are_single_method_use_cases`, `hex_4_event_subscribers_are_named_and_placed`, `hex_4_use_case_contracts_do_not_expose_domain_types` | `cargo test` |
| HEX-4 `*Workflow`/`*WorkflowError` solo en `application/src/workflows/`, sin implementar un `UseCase`, y `api` nunca los nombra; ERR-1 los cubre también (`impl Error` prohibido) | `tests/naming.rs::hex_4_workflows_are_internal_to_application`, `tests/errors.rs::err_1_application_*` | `cargo test` |
| HEX-4 el contrato no expone `domain` (tampoco el del kernel: `kernel::domain`, o `shared::domain` en legacy): campos públicos y variantes de `*Command`/`*Query`/`*Response`/`*Error`, firmas de `ports/inbound` y `pub use` del dominio en `application`, con ruta completa o con nombre importado | `tests/naming.rs::hex_4_use_case_contracts_do_not_expose_domain_types` (`syn`). Cargo no basta: `api` puede usar un valor de dominio que le llega por un campo público sin declarar el crate | `cargo test` |
| HEX-4 / ERR-2 firma del caso de uso: `execute(&self, {Verb}{Noun}Command \| {Verb}{Noun}Query)` devuelve `Result<{Verb}{Noun}Response, Failure<{Verb}{Noun}Error>>` (o `Fault` sin árbol A), directo o en un `BoxFuture`. Los tres tipos están definidos en `commands/{verb_noun}/` o `queries/{verb_noun}/`. Sin datos que devolver, `{Verb}{Noun}Response` es un struct vacío (`pub struct VerifyAccountResponse;`), nunca `()`: `Result<(), …>` es una sola violación que lo nombra. La identidad del llamador va en el comando, no como segundo argumento. Sin alias de tipo en la firma. Sin árbol A, `Result<…, Fault>` y ningún `{Verb}{Noun}Error`. Los nombres con siglas van agrupados en el directorio: `VerifyHTTPToken` → `verify_http_token` | `tests/naming.rs::hex_4_use_case_signatures_are_their_own_contract` (`syn`) | `cargo test` |
| HEX-5 puertos salientes con sufijo de rol (incluido `Publisher`) o un nombre propio de la lista (`UnitOfWork`), nunca `Port` | `tests/naming.rs::hex_5_outbound_ports_are_named_by_role` | `cargo test` |
| HEX-5 / TDD-2 adaptadores `{Prefijo}{Concepto}Adapter`, en todo el workspace (`src/` y `tests/`, también `#[cfg(test)]`): todo tipo que implementa un puerto de `ports/outbound` o una capacidad del kernel. Concepto es el puerto sin su rol, o la capacidad completa. En código de test, el prefijo es `Fake`, `Fixed`, `Stub` o `Spy`. En producción, el prefijo no está vacío, no empieza con uno de esos, y el adaptador vive en infraestructura (`contexts/{ctx}/infrastructure*` o `infrastructure/*`) o en un puente (`bridges/*`) | `tests/naming.rs::hex_5_adapters_are_named_by_technology_and_concept` (`syn`) | `cargo test` |
| HEX-8 el kernel no declara dependencias (ni de test ni por `target`), sus traits públicos son marcadores de modelo o capacidades de la lista cerrada, y los marcadores no declaran métodos, tipos ni constantes (`pub trait AggregateRoot {}`; admiten supertraits estándar u otro marcador, nunca una capacidad) | `tests/kernel.rs::hex_8_*` (`toml` + `syn`) | `cargo test` |
| HEX-6 vocabulario de DTOs y `{Caso}Http*` en `api` | `tests/naming.rs::hex_6_*` | `cargo test` |
| HEX-6 tipos de un puerto saliente: todo tipo definido en `application` que aparece en su firma vive en `ports/outbound/dtos/` (también sus errores declarados; `dtos/` o `dtos.rs`). Un nombre del dominio, del kernel o de `std` no cuenta aunque `application` tenga un homónimo | `tests/naming.rs::hex_6_outbound_port_types_live_in_dtos` (`syn`) | `cargo test` |
| HEX-7 una ruta `X::restore` (llamada o valor de función, `.map(X::restore)`) solo en `infrastructure*` y `domain`: en application, api, edge, puentes, el kernel y `apps/*` es una violación, salvo bajo un `cfg` que menciona `test` (los tests y los dobles de `testing`). Es por nombre: cuenta el `restore` de cualquier tipo. Que dentro de infrastructure lo use un adaptador de persistencia lo revisa el revisor | `tests/output.rs::hex_7_restore_only_in_persistence_adapters` (tokens) | `cargo test` |
| HEX-7 ningún tipo de `domain` ni de `application` fuera de `ports/outbound` se llama `…Service` (structs, enums y traits, también en código de test) | `tests/naming.rs::hex_7_service_suffix_is_only_an_outbound_role` (`syn`) | `cargo test` |
| ERR-1/RS-2 cada `expect` de producción empieza con `"invariante:"` (o `"pendiente:"`, la forma transitoria de una firma que pasa a ser falible, TDD-1). También `expect_err` y raw strings. Recorre el kernel, los contextos, `edge/*`, `infrastructure/*` y `apps/*`, no `tools/*`, y omite lo que está bajo un `cfg` que menciona `test` (los tests y los dobles de `testing`). Un método propio llamado `expect` también cuenta: renombrarlo. Que el invariante lo sea y que `"pendiente:"` no sobreviva, lo revisa el revisor | `tests/output.rs::rs_2_expect_names_the_invariant` (tokens) | `cargo test` |
| ERR-1/RS-2 cada `panic!` y `unreachable!` de producción empieza con `"invariante:"` (o `"pendiente:"`: el brazo del `fold` de una variante nueva en el commit del contrato, TDD-1), con el mismo recorrido; `unreachable!()` sin mensaje también cuenta. `std::panic::panic_any` y los `assert*!` con mensaje los revisa el revisor. `todo!` y `unimplemented!` los prohíbe clippy (`[workspace.lints.clippy]`) | `tests/output.rs::rs_2_panics_name_the_invariant` (tokens) | `cargo test` |
| HEX-4/RS-3 forma de los puertos: cada método de un trait de `application/ports/{inbound,outbound}` (también en legacy) devuelve `BoxFuture`, sin `async fn`. Con argumentos prestados (referencias o rutas con lifetime, salvo `'static`), un único lifetime en `&'a self`, en cada `&'a T` y en `BoxFuture<'a, …>`; por valor, `&self` y `BoxFuture<'_, …>` (o `&'a self` y `'a`). Sin `&mut self` ni argumentos `impl Trait`. También en módulos en línea. Las capacidades del kernel no están en `ports/` | `tests/port_shape.rs::rs_3_ports_return_box_future_with_a_single_lifetime` (`syn`) | `cargo test` |
| ERR-1/RS-2 ningún error de dominio implementa `std::error::Error` (tampoco dentro de un `macro_rules!`) | `tests/errors.rs::err_1_domain_errors_do_not_implement_std_error` (`syn`) + compilador: `?` no convierte el error en `Fault` | `cargo test` |
| ERR-1 en `application` tampoco: las hojas de `errors.rs`, los `*Error` de `commands/` y `queries/` (`{Verb}{Noun}Error`), y los errores de los puertos (los `*Error` de `ports/` y todo `E` de un `Failure<E>` en `ports/`). El `impl` se busca en cualquier archivo del crate, y uno generado por macro sobre `$tipo` cuenta | `tests/errors.rs::err_1_application_errors_do_not_implement_std_error` (`syn`) | `cargo test` |
| ERR-4 el núcleo no escribe en la salida: el kernel, `domain` y `application` no invocan `println!`, `eprintln!`, `print!`, `eprint!` ni `dbg!` (también con ruta `std::…!`, dentro de otra macro o de un `macro_rules!`). Exento lo que exige `test`: `#[cfg(test)]`, `#[cfg(all(test, …))]`, `#![cfg(test)]` y los archivos de un `#[cfg(test)] mod x;`. `testing` (`cfg(any(test, feature = "testing"))`) no está exento. Los crates de logging ya los impide `hex_2_core_*` | `tests/output.rs::err_4_*` (`syn` + tokens) | `cargo test` |
| ERR-4 la capa api y el borde tampoco: `contexts/*/api` (en legacy, `src/infrastructure/http`) y `edge/*`, con las mismas exenciones de test. El árbol B se traduce con `unexpected(&fault, reporter)`, y el único que escribe es el adaptador del `FaultReporter` (`infrastructure/stderr`). `infrastructure/*` y el composition root (`apps/server`: errores de arranque, antes de que exista el reporter) no se recorren; un `apps/api` central es capa api y sí | `tests/output.rs::err_4_driving_adapters_do_not_write_to_output` (`syn` + tokens) | `cargo test` |
| ERR-4 el `fold` de un adaptador driving nombra cada variante de los enums de `application` y del kernel (el contrato, sus enums de campos y recursos, `Failure`). Un comodín (`_`, una variable, `..`) cuenta en la posición donde otro brazo del mismo `match` nombra un enum, también anidado (`Err(_)`, `Failure::Expected(_)`, `{Verb}{Noun}Field::Card(_)`), dentro de campos de struct, referencias, paréntesis y tuplas. Un `if let`, `let … else` o `matches!` sobre uno de esos enums también cuenta. Límites: el enum se reconoce por nombre (uno de `api` con el mismo nombre se tomaría por contrato); `Hoja(_)` solo, sin otro brazo que nombre su contenido, no cuenta; no mira `#[cfg(test)]` ni un `match` sobre texto | `tests/errors.rs::err_4_driving_folds_*` (`syn`) | `cargo test` |
| ERR-4 un extractor `Extension<T>` en `contexts/*/api` (en legacy, `src/infrastructure/http`) y `edge/*` va en `Option<Extension<T>>` (o `Result<Extension<T>, _>`): sin envolver, si falta la capa que lo inserta, axum responde 500 sin `unexpected` ni `FaultReporter`. El handler responde la ausencia: el error del contrato si es de negocio (la identidad sin el middleware, 401), `unexpected` si es de cableado. Parámetros de funciones, métodos y closures, con los alias del archivo (`use … Extension as X` en cualquier módulo, `type X = Extension<…>`). No lee el código de test (`cfg` con `test`, también `all(test, …)`, y los archivos de un `#[cfg(test)] mod x;`). Límites: `Extension` se reconoce por nombre (un tipo propio o de otro crate con ese nombre cuenta); un extractor propio con `FromRequestParts` que lee `parts.extensions` no se ve (lo revisa el revisor, prioridad 4) | `tests/errors.rs::err_4_extensions_are_optional` (`syn`) | `cargo test` |
| ERR-4 un 500 solo sale de `unexpected`: en api, en `apps/*` y en el borde, el código de producción no escribe `INTERNAL_SERVER_ERROR` (con cualquier ruta, también dentro de macros) ni el número 500 como primer argumento de `from_u16`, `status` o `try_from` (con sufijo: `500_u16`). En el borde, el archivo que define `UnexpectedProblem` está exento: ahí está el 500 de `unexpected`, que reporta el `Fault`. Infrastructure no se revisa (un adaptador driven lee el 500 de un tercero para traducirlo, ERR-3; el idiom es `status.is_server_error()`), ni el núcleo, que no ve `http` (HEX-2). No lee el código de test (`cfg(not(test))` sí se lee). Límite: va por tokens, así que un 500 en una constante numérica o una variable (`from_u16(code)`) no se ve. Los pánicos los responde `unexpected` desde `CatchPanicLayer::custom` en `apps/server`, con sus tests | `tests/errors.rs::err_4_internal_server_error_only_at_the_edge` (tokens) | `cargo test` |
| `unwrap` prohibido; `unsafe` prohibido; `todo!` y `unimplemented!` prohibidos, también en los tests; `dbg!` prohibido fuera de los tests | `[workspace.lints]` y `clippy.toml` | `cargo clippy -D warnings` |
| HEX-1…6, HEX-7 (nombres), HEX-8, ERR-1, ERR-4 mientras el agente edita | Hook `PostToolUse` de craft-backend: `rustfmt` + `cargo test -p architecture` | cada edición de `.rs`/`Cargo.toml` (~1 s) |
| Todo lo anterior antes de cerrar | Hook `Stop` de craft-backend: tests de arquitectura y `clippy --no-deps -D warnings` sobre los crates de la arquitectura, reportados juntos; con los dos en verde, `cargo test --workspace` | al terminar, si hay cambios Rust sin commit |
| TDD-2 / ERR-3 el doble y los adaptadores cumplen el mismo contrato del puerto | Batería de contrato (`application::testing::contracts`) | `cargo test` |
| HEX-7, ERR-1…3, TDD-1 (test antes o junto a la producción en el diff y en el orden de commits) | `architecture-reviewer`. Los hooks garantizan verde, no rojo primero | revisión |

**Sin material no hay verde (`ARCH_REQUIRE_MATERIAL`).** Un test de arquitectura que no
encuentra nada sobre qué actuar es indistinguible de uno que verificó todo. Cada test informa
cuántos elementos revisó por conjunto (crates de una capa, archivos, tipos de una categoría;
visible con `cargo test -p architecture -- --nocapture`), a través de `assert_no_violations`
de `tests/common/mod.rs`. Con `ARCH_REQUIRE_MATERIAL=1`, un conjunto vacío es un fallo que
nombra la regla y lo que faltó. Sin la variable pasa, porque en un proyecto recién creado
puede ser legítimo que todavía no haya, por ejemplo, `queries/`. El CI del harness la activa
sobre la plantilla; el CI mínimo de abajo, el que hereda un proyecto, no.

**Exenciones de material (`material-exempt.txt`).** Un proyecto que activa la variable puede
tener un conjunto vacío para siempre: sin eventos, no hay implementaciones de un
`EventSubscriber`; con todos los puertos en `Fault`, no hay errores declarados de puertos. En
vez de apagar la variable, se exime ese conjunto, uno por línea:

```
hex_4_event_subscribers_are_named_and_placed | implementaciones de un EventSubscriber en application (fuera de tests) | sin eventos de dominio (decisión D4)
```

El conjunto es el texto exacto que el test informa (`revisó 0 …` con `--nocapture`), y el
motivo es obligatorio. La exención funciona como la línea base, solo se achica: si el conjunto
deja de estar vacío, el test eximido pide borrarla (falla con o sin la variable), y también
falla si el conjunto no es suyo. `ratchet.rs::ver_1_material_exemptions_name_tests` falla si
la línea no tiene motivo, si se repite o si el test no existe o no revisa material (no llama a
`assert_no_violations`). El hook `pre-edit` bloquea al agente cualquier exención nueva,
también con `CRAFT_BACKEND_BASELINE_INIT=1`: la escribe el usuario a mano. Borrarla no se
bloquea, a propósito: agregar una exención apaga una regla y requiere una persona; quitarla
endurece la verificación, como achicar la línea base, y la hace el agente cuando el test lo
pide. La plantilla la trae
vacía. Si una versión del harness renombra un test o el texto de un conjunto, el CHANGELOG lo
dice con el mapeo viejo → nuevo, como con las claves de `baseline.txt`.

**Hooks del plugin.** Se activan solos en cualquier workspace con
`tools/architecture/Cargo.toml`; fuera de eso no hacen nada. Se pueden apagar con
`CRAFT_BACKEND_HOOKS=0` (ambos) o `CRAFT_BACKEND_STOP_GATE=0` (solo Stop). El gate de
Stop bloquea una sola vez por turno. Si el fallo lo causó el cambio del agente, lo
corrige antes de terminar (VER-1). Si el rojo es intencional (fase roja de TDD) o el
agente cree que el test está mal, no lo modifica: explica el estado y por qué, y
termina (TDD-1).

**CI mínimo:**

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

## Migración incremental

### Formato al copiar de la plantilla

La plantilla publica `rustfmt.toml` (`style_edition = "2024"`, estable). En un
proyecto nuevo, copiar un archivo tal cual da un archivo idéntico. Si el
proyecto ya tiene su `rustfmt.toml` (por ejemplo, con opciones de nightly como
`imports_granularity`), se conserva el del proyecto: después de copiar, `cargo
fmt` deja la copia distinta solo en formato (orden y agrupación de `use`), no en
contenido. Al comparar con la plantilla, se compara después de `cargo fmt`, y
el commit de la copia lo dice ("copiado de `<tag>`, reformateado por el
`rustfmt.toml` del proyecto").

### Features de `tokio`

`[workspace.dependencies]` declara `tokio = "1"`, sin features, y cada miembro
pide las suyas: `apps/server`, `macros`, `rt-multi-thread` y `net`; un
adaptador bloqueante, `rt`; los tests con `#[tokio::test]`, `macros` y `rt`.
Cargo suma las features del workspace a las del miembro y no deja quitarlas: con
las de `apps/server` en el workspace, un adaptador que solo necesita `rt` las
recibía todas. Los crates que dependen de `axum` (`api`, `edge/http`,
`apps/server`) reciben `macros`, `rt` y `net` por su feature `tokio`; declararlas
dice lo que el crate usa.

Un build del workspace unifica las features de todos los miembros, así que un
crate al que le falta una feature compila igual dentro de `cargo test
--workspace`. Solo falla compilado solo (`cargo check -p <crate>
--all-targets`): el CI de la plantilla lo hace con cada miembro.

`members` lista `tools/architecture`, no `tools/*`: un directorio de
herramientas sin `Cargo.toml` (`tools/scripts`) rompería el workspace con
`failed to load manifest`.

### Copiar un crate antes de usarlo

Un crate de la plantilla que se copia antes de que lo use otro (por ejemplo,
`edge/http` antes de que un contexto tenga su crate `api`) entra en los
`members` del workspace, pero **no** en `[workspace.dependencies]`: ahí cargo
nightly avisa `unused workspace dependency` (el lint
`cargo::unused_workspace_dependencies`, en `warn` por defecto). No lo apaga
`-D warnings`, que es de rustc, así que el CI no falla, pero el aviso sale en
cada build. Su línea en `[workspace.dependencies]` llega en el mismo commit que
su primer dependiente. Mientras tanto se compila y se testea igual, como
miembro. La plantilla lo aplica a `infrastructure-system`: `SystemClockAdapter`
todavía no tiene dependiente.

### Separar un contexto legacy en crates por capa

**La receta.** Partir `contexts/{ctx}` (un crate, con las capas como módulos)
en `contexts/{ctx}/{domain,application,infrastructure,api}` cambia todas las
rutas `crate::{capa}::…`, también las que no cruzan capas. Para que el commit
que mueve siga siendo mecánico:

1. **Antes de mover, en commits propios, en el lugar:**
   - los imports dentro de una misma capa pasan a rutas relativas a la capa
     (`crate::application::ports::X` → `super::ports::X`, o
     `super::super::…` desde un archivo más hondo), que no cambian al mover;
   - las macros `#[macro_export]` de las baterías nombran
     `$crate::testing::…`, no `$crate::application::testing::…` (`$crate` no
     admite una ruta relativa), con un reexport temporal en el `lib.rs` legacy,
     con el `cfg` del módulo, para que sigan compilando:
     ```rust
     #[cfg(any(test, feature = "testing"))]
     pub use application::testing;
     ```
   - los helpers de test del dominio que application necesita, detrás de la
     feature `testing` (abajo).
2. **Durante la migración, `members` explícitos** en el `Cargo.toml` raíz
   (`"contexts/iam", "contexts/communities/*"`): `contexts/*` no ve un
   contexto ya partido y `contexts/*/*` toma `contexts/iam/src` como miembro.
3. **El commit que mueve:** cada `src/{capa}/mod.rs` pasa a
   `{capa}/src/lib.rs` del crate nuevo, con su contenido. Solo cambian
   líneas `use` y `mod`: las que cruzan capas (`crate::domain::X` →
   `iam_domain::X`), y el `lib.rs` legacy y los `mod.rs` que solo declaran
   módulos. Los manifiestos se reescriben. La línea base nunca crece: las
   violaciones de código se corrigen en el lugar antes de mover, y la partición
   puede cerrar entradas del manifiesto legacy (`contexts/{ctx}/Cargo.toml#…`,
   p. ej. `axum` en domain y application), que se justifican en el PR. El
   reexport temporal desaparece con el `lib.rs` legacy en este commit.
4. **Verificación:** `check_moves.py --split-legacy` (skill
   `craft-backend:adoption`, `scripts/`) comprueba que en cada `.rs` solo
   cambian líneas de `use` o `mod` que importan los mismos nombres, que los
   `mod` quitados y agregados cuadran, y que la línea base no crece; lista los
   manifiestos y las entradas que se cierran para la revisión.

**Los helpers de test del dominio.** En un crate legacy, los tests de
application pueden usar helpers del dominio
marcados `#[cfg(test)]` y `pub(crate)` (constructores de entidades en un estado
dado, por ejemplo). Al separar `{ctx}-domain` de `{ctx}-application` dejan de
compilar: `cfg(test)` solo vale dentro del crate que se testea, y `pub(crate)`
no cruza crates. Se resuelve **antes de mover, en el lugar**, en un commit
propio, para que el commit del movimiento siga sin cambios de contenido:

```rust
// contexts/iam/src/domain/account_factory.rs (legacy), antes de mover
#[cfg(any(test, feature = "testing"))]
impl AccountFactory {
    /// Solo para tests: una cuenta ya confirmada.
    pub fn dummy_account() -> Account { … }
}
```

```toml
# contexts/iam/Cargo.toml (legacy): la feature existe desde ya
[features]
testing = []
```

Al separar, la feature pasa a `{ctx}-domain` y `{ctx}-application` la activa
solo en sus tests, como `{ctx}-infrastructure` activa hoy la `testing` de
`{ctx}-application` (la de los dobles y las baterías):

```toml
# contexts/iam/domain/Cargo.toml
[features]
testing = []

# contexts/iam/application/Cargo.toml
[dependencies]
iam-domain.workspace = true

[dev-dependencies]
iam-domain = { workspace = true, features = ["testing"] }
```

En producción el helper no se compila. Si el helper solo encadena la API
pública del dominio (`Account::create` y luego `confirm`), la otra forma es la
de la plantilla: los tests de application construyen las entidades con esa API,
o con un helper en `{ctx}-application::testing`, y el dominio no necesita la
feature. Si el helper construye un estado que la API pública no alcanza en un
paso (o que obligaría a exponer un constructor de más), la feature del dominio
es la forma.

### Trinquete: `tools/architecture/baseline.txt`

Al adoptar el harness en un proyecto existente, los tests de arquitectura
fallan por violaciones que no se pueden corregir de una vez. La línea base las
registra y el trinquete impide que crezcan:

1. **Se llena con la auditoría inicial** (skill `craft-backend:adoption`) y solo
   vuelve a llenarse al sincronizar `tools/architecture` con una versión del harness
   que cambia las claves (`/craft-backend:adoption sincronizar <tag>`, en un PR
   propio): una línea
   `<test> <clave> [n]` por clave distinta. `<test>` es el nombre de la función
   del test. `<clave>` es lo que el mensaje pone antes del primer `:`: la ruta
   del archivo, o `ruta/Cargo.toml#sección.paquete` en los tests de
   dependencias (por ejemplo `#dev-dependencies.tokio`). `n` es cuántas
   violaciones de esa clave se admiten, 1 si se omite.
   Las entradas no se escriben a mano. Con la línea base vaciada hasta la cabecera:
   ```
   ARCH_BASELINE_PRINT=1 cargo test -p architecture --no-fail-fast -- --nocapture 2>&1 \
     | grep -o 'baseline: .*' | sed 's/^baseline: //' | sort > /tmp/baseline-entries.txt
   ```
   y las entradas se agregan a `baseline.txt` con la herramienta de edición (Write), no
   con `>>`: así las ve el hook `pre-edit`, que exige `CRAFT_BACKEND_BASELINE_INIT=1`.
   Cada test imprime `baseline: <test> <clave> [n]` por clave, con el conteo ya
   calculado, en una sola escritura (`ratchet.rs::ver_1_baseline_lines_*` y
   `ver_1_baseline_print_only_with_the_variable`). `grep -o` y no `sed -n 's/^…//p'`:
   con un solo hilo de test, libtest deja `test <nombre> ... ` en la misma línea. Una
   clave de `[target.'cfg(…)'.dependencies]` va sin espacios. `--no-fail-fast` es
   obligatorio: sin él, `cargo test` se corta en el primer binario de test que
   falla y las entradas de los demás no aparecen. La variable no cambia el
   resultado: el test falla igual, así que olvidarla activa no apaga el trinquete.
2. **Solo se achica.** El test falla si aparece una clave que no está en la
   línea base o si una clave supera su `n`. También falla si una entrada ya no
   viola (`borrar de baseline.txt: …`) o viola menos (`actualizar en
   baseline.txt: … n`). En un refactor que corrige una violación, el rojo va
   primero: se borra o baja la entrada, se ve fallar el test con esa violación
   y se corrige hasta verde. Que nadie *agregue* una línea
   lo bloquea el hook `PreToolUse` de craft-backend en las ediciones del
   agente; el llenado inicial se hace con `CRAFT_BACKEND_BASELINE_INIT=1`, exportada
   **antes de abrir la sesión** (`CRAFT_BACKEND_BASELINE_INIT=1 claude`): el hook
   hereda el entorno de Claude Code al arrancar, y exportarla a mitad de sesión no
   llega. Antes de vaciar la línea base, compruébala (`echo
   $CRAFT_BACKEND_BASELINE_INIT` debe dar `1`); el hook `SessionStart` también avisa
   que la sesión tiene el trinquete abierto. Una edición por shell o a mano la ve el
   revisor del PR.
3. **Corregir en el lugar y después mover.** La línea base no sigue los
   movimientos: mover un archivo con entradas da a la vez una violación nueva y
   una entrada para borrar. Primero se corrige en la ruta vieja y se borra la
   entrada; después se mueve. Si las dos cosas aparecen juntas, el test lo
   sugiere.
4. **Los ids son verificados.** `ver_1_baseline_ids_match_tests` exige que cada
   llamada a `assert_no_violations` pase el nombre de su función y que cada
   `<test>` de la línea base exista.

En un proyecto creado desde la plantilla, `baseline.txt` queda solo con la
cabecera.

### Contextos legacy

Un workspace puede tener contextos ya separados por capas y otros *legacy* (un
solo crate en `contexts/{ctx}/Cargo.toml`, con las capas como módulos) mientras
se migra. `tools/architecture` trae un modo legacy, en
`tests/common/legacy.rs` y detrás de la feature `legacy` (activa por defecto):

- **Kernel:** si no hay `kernel/`, el kernel es `shared/` (`legacy::KERNEL_DIR`;
  cámbialo si el proyecto le da otro nombre).
- **Capas virtuales:** cada módulo `src/{domain,application,infrastructure}` de
  un crate legacy (directorio, archivo `src/domain.rs`, o ambos) se clasifica
  como esa capa, y `src/infrastructure/http` como Api, que se asume driving y
  no se lee también como Infrastructure. `lib.rs`, `main.rs` y los módulos con
  otro nombre (`src/api/`, `src/http/`) no se leen: ajusta `legacy::MODULES` si
  el proyecto usa otros. Todas comparten el manifiesto, así que lo que declara cuenta en cada
  capa: un contexto legacy con `axum` viola HEX-2 en domain y en application
  hasta que se separe. Esas violaciones van a la línea base (la misma clave
  `ruta/Cargo.toml#…` con su conteo). Como el manifiesto no distingue capas,
  `hex_2_core_imports_only_std_and_the_kernel` cuenta además cada archivo de
  domain, application y del kernel que nombra el crate: un `use` nuevo en
  otro archivo falla aunque el paquete ya tenga entrada.
- **HEX-4 actúa en legacy:** en application, el dominio es `crate::domain`
  (también importado, por nombre o con `super::…::domain`), así que un
  contrato que lo expone se detecta antes de separar el crate. Las reglas de
  ubicación (workflows, subscribers, el rol `Service` en `ports/outbound`)
  resuelven las rutas por capa: `src/workflows` es `src/application/workflows`.
  HEX-3 reconoce el kernel legacy (`shared::Fault`).
- **Límites conocidos:** un contexto legacy no puede depender de `edge/*`
  (HEX-1 prohíbe `Domain → Edge`, y el manifiesto es compartido). Un crate
  migrado que dependa de uno legacy falla en HEX-1; el mensaje nombra una de
  las capas virtuales, porque comparten el nombre del crate (también falla un
  `apps/api` central que monte un contexto legacy). Un reexporte del dominio
  desde `lib.rs` (`pub use domain::Account` y luego `crate::Account`) no se
  detecta. Tampoco por capa: HEX-6 trata un reexporte del crate de
  dominio en application (`pub use iam_domain as domain;`) como application,
  así que con un homónimo en application da una violación. Se nombra el crate
  de dominio por su nombre (`iam_domain::…`); el reexporte, además, abre a
  `api` el dominio a través de application (HEX-1).
- **Se borra al terminar:** cuando no queda ningún contexto legacy y el kernel
  está en `kernel/`, se borran:
  - `tests/common/legacy.rs`, `tests/legacy.rs`, `tests/fixtures/legacy/` y
    `tests/fixtures/mixed/` (todo legacy);
  - la sección `[features]` de `tools/architecture/Cargo.toml`;
  - lo que lleva `#[cfg(feature = "legacy")]` (los tests sobre esos fixtures, el
    campo `Crate::legacy`), y los `#[cfg(not(feature = "legacy"))]` quedan sin
    atributo;
  - cada uso de `is_legacy()` (todos llevan un comentario `legacy:`): se
    reemplaza por `false` y se simplifica la rama; después, el método
    (`grep -rn 'legacy'` no debe dejar nada fuera de los comentarios que
    nombran este README).

  Antes de borrar, `cargo test -p architecture --no-default-features` muestra
  el resultado: sin la feature, `is_legacy()` es siempre `false` y esas ramas
  son código muerto. Cada detector tiene su caso en `tests/fixtures/layered/`
  (un workspace por capas), así que ninguno queda sin un test que pruebe que
  detecta; el CI de la plantilla corre las dos configuraciones. `module_path` y
  la resolución de `super::` no son legacy: HEX-6 las usa también por capa.
- El gate de Stop aplica clippy solo a los crates de la arquitectura (`--no-deps -p …`);
  los tests sí corren en todo el workspace. Así el código legacy con warnings no
  bloquea, pero un test legacy roto sí.
- Con contextos legacy, lista los miembros explícitamente
  (`"contexts/iam", "contexts/communities/*"`): el glob `contexts/*/*` tomaría
  `contexts/iam/src` como miembro y `exclude` no lo evita.

### `tests/` de los crates

Los `tests/` de un crate no definen tipos de producción, así que las reglas de
contratos, errores, salida, puertos y vocabulario (HEX-3, HEX-4 de contratos,
HEX-6, ERR-1, ERR-4) leen solo `src/`. Lo que sí rige en `tests/`: sus
dependencias (`[dev-dependencies]`, por HEX-2), los nombres de adaptadores y
dobles (HEX-5, TDD-2) y que los tests de api no llamen a handlers ni a
workflows (HEX-4). En un contexto legacy, `tests/` no
pertenece a ninguna capa y no se lee.

## Violaciones típicas en Rust

| En vez de | Usar |
|-----------|------|
| Un crate por contexto con capas como módulos | Un crate por capa (RS-1) |
| Rutas HTTP dentro de `infrastructure` junto a la persistencia | Crate `{ctx}-api` separado; `api` e `infrastructure` no se ven (HEX-1) |
| `trait DomainError` o `ApplicationError` en el kernel (marcadores de Java) | Nada: el `enum` `{Verb}{Noun}Error` ya cierra el contrato. En Rust el kernel no declara marcadores de error (HEX-8) |
| `uuid`, `serde`, `chrono` en `domain`/`application` | Solo `std` + kernel; la implementación va en infraestructura |
| `trait CommunityRepositoryPort` | `trait CommunityRepository` |
| `PasswordService` en el dominio | `PasswordPolicy` (HEX-7) |
| `trait TokenVerifier` en un `shared` que ven todos los contextos | `VerifyAccessTokenUseCase` en `iam` y su middleware en `iam-api`, que el composition root aplica (HEX-1) |
| `JWT_SECRET` con valor por defecto, o `#[derive(Debug)]` en la configuración | Obligatorio al arrancar; `Config` sin `Debug` (ERR-4) |
| Todo el cableado en un `main.rs` que crece con cada contexto | Un `contexts/{ctx}.rs` por contexto que devuelve su `{Ctx}Api` |
| `AccountFactory::create` / `::reconstitute`, que reciben `String` | `Account::create` / `Account::restore`, que reciben value objects; el adaptador traduce los `String` persistidos |
| `PostgresCommunityRepositoryAdapter`, `UuidIdGenerator` | `PostgresCommunityAdapter`, `UuidIdGeneratorAdapter` (HEX-5) |
| Un trait de negocio en el kernel porque dos contextos lo usan (`CommunityLookup`) | Un puerto en el `application` de cada contexto, o un `Client`. El kernel solo admite las capacidades de HEX-8 |
| Inbound `CommunityCreationPort` + impl `CreateCommunityUseCase` | Inbound `CreateCommunityUseCase` + impl `CreateCommunityHandler` |
| `impl Error for InvalidCommunitySlug` (o en `domain_error!`) "para que `?` compile" | Solo `Debug` + `Display`; traducir a una hoja, o a `Fault` a mano si es dato corrupto (ERR-1) |
| Un `SystemError` global en todas las firmas | `Failure<{Verb}{Noun}Error>` acotado |
| Errores clasificados por capa (`Domain`/`Application`/`Infrastructure`) | Clasificados por árbol: `Expected` / `Unexpected` |
| Mapear a HTTP por código de error string (`match code { "X" => 409 }`) | `match` exhaustivo sobre el enum del contrato |
| `async-trait` en el núcleo | `BoxFuture` del kernel |
| Importar el dominio de otro contexto | Vista propia del concepto o puerto `Client` |
| `.unwrap()` | `.expect("invariante: …")` o propagar con `?` |
| `.env` con secretos versionado | `.env` en `.gitignore`; `.env.example` sin valores |
