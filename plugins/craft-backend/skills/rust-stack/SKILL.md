---
name: rust-stack
description: Cómo se expresan los principios craft-backend (hexagonal, errores, TDD) en Rust con un workspace Cargo. Usar SIEMPRE que se trabaje en un backend Rust con crates por capa (`kernel/`, `contexts/*/domain`, `contexts/*/application`, `contexts/*/infrastructure`, `contexts/*/api`, `edge/http`, `apps/server`), al crear un contexto, crate, caso de uso, puerto, adaptador, error o test en Rust, o al revisar un `Cargo.toml`. Se usa junto con hexagonal-architecture, error-handling y tdd.
---

# Rust (craft-backend)

Complementa `hexagonal-architecture`, `error-handling` y `tdd`: esas skills
dicen **qué**; esta dice **cómo en Rust**. **Cárgalas también antes de crear o
modificar algo** (las que no estén cargadas): esta skill no repite sus reglas.

- `references/rust.md`: guía completa (decisiones RS-1 a RS-4, tablas de traducción).
- `references/template/`: workspace de referencia que compila y pasa todos los tests.
  **Antes de crear algo nuevo, copia la forma del archivo equivalente en
  `contexts/communities/`** (o `contexts/iam/` para una query, un puerto sin errores
  declarados o un middleware).

## Decisiones del stack

- **RS-1: un crate por capa**, en `contexts/{ctx}/{domain,application,infrastructure,api}`.
  Cada dependencia hereda del workspace (`dep.workspace = true`; la versión, en la raíz).
  El crate se nombra `{ctx}-{capa}`. Un driver de base va en su propio crate,
  `contexts/{ctx}/infrastructure-{tecnología}` (PER-4), con un ADR de persistencia
  en `docs/adr/` (PER-1); una consulta a otro contexto, en un puente
  `bridges/{consumidor}-{proveedor}` (PER-2). Cómo se implementa cada uno (selección por
  configuración, baterías contra contenedor, migraciones, Mongo, outbox):
  `references/rust.md`, «Persistencia». `{ctx}-api` solo ve su `{ctx}-application`,
  `edge-http` y el kernel. `edge/http` (Problem Details, `AuthenticatedAccount`,
  `unexpected`) es lo único compartido del borde. `apps/server` (o `app/`) es el
  composition root y compone las rutas. No hay dependencias entre contextos.
- **RS-2: árbol B = `kernel::Fault`**, propagado con `?`. Firmas:
  `Result<T, Failure<{Verb}{Noun}Error>>` en casos de uso, `Result<T, Fault>` en
  puertos sin errores declarados. `panic!`/`expect("invariante: …")` solo para bugs.
  **`unwrap` prohibido.** Los errores de dominio no implementan `std::error::Error`:
  así `?` no los convierte en `Fault`. La conversión a `Fault` se escribe a mano y
  solo para datos persistidos corruptos.
- **RS-3: puertos async con `kernel::BoxFuture`**. Nunca `async-trait` en el núcleo.
  Firma canónica: un único lifetime `'a` para `self` y para los argumentos
  prestados, así el future puede tomar prestado todo sin clonar:
  ```rust
  fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<(), Fault>>;
  ```
  Puertos entrantes con argumento por valor: `fn execute(&self, command: C) -> BoxFuture<'_, …>`.
  Implementación: `Box::pin(async move { … })`, o `Box::pin(ready(x))` si es síncrona.
  Trabajo bloqueante o de CPU (un hasher, un driver síncrono): `spawn_blocking`
  dentro del future, con el `JoinError` como `Fault`, y su batería con `run:` sobre
  un runtime de tokio real (ver "Adaptador bloqueante" en `references/rust.md`).
  En una adopción con el puerto todavía síncrono (desviación de RS-3 registrada
  en el inventario y en `baseline.txt` por
  `rs_3_ports_return_box_future_with_a_single_lifetime`), su batería de contrato ya nace con `async fn` y la macro
  con `run: block_on`, sin `.await`, y `#![expect(clippy::unused_async)]` en el
  módulo. Al pasar a `BoxFuture` se agregan los `.await`, se borra el `expect`
  y el `run` de los adaptadores con E/S pasa a un runtime real (ver "Puerto
  todavía síncrono" en `references/rust.md`).
- **RS-4: `cargo test -p architecture`** verifica dependencias y nombres. Si falla,
  corrige el código, **no el test**. `tools/architecture/baseline.txt` (trinquete)
  solo se achica: nunca agregues una línea; borra o actualiza la que el test pida.

## Para un caso de uso nuevo (orden TDD)

1. `domain`: value objects/comportamiento + test puro, si hay reglas nuevas.
2. `application/src/commands/{caso}/` (o `queries/`): `command.rs`, `response.rs`,
   `error.rs` (enum con una variante por hoja de `errors.rs`) y el test en `handler.rs`.
   Rojo primero.
3. `application/src/ports/inbound/{caso}.rs`: `trait {Verb}{Noun}UseCase` con `execute`.
4. `handler.rs`: `{Verb}{Noun}Handler` con `Arc<dyn Puerto>`. Errores de dominio
   → `Failure::expected(Hoja { … })`, nunca envueltos. Si el agregado registra
   eventos: `let (agregado, events) = ….take_events();`, guarda y después
   `self.events.publish(&events).await?` (como `CreateCommunityHandler`).
5. Puertos salientes nuevos en `ports/outbound/` + su fake en `testing.rs`.
6. Adaptador en `infrastructure` (`{Tecnología}{Concepto}Adapter`) + su test.
7. `contexts/{ctx}/api`: `{Caso}HttpRequest`/`{Caso}HttpResponse`, `match`
   exhaustivo hacia un helper por hoja que devuelve `edge_http::Problem` con su
   `code` (`src/codes.rs`), y el test con `oneshot` y un `UseCase` stub.
8. Agrega el campo al `{Ctx}Api` y haz el wiring en `apps/server/src/contexts/{ctx}.rs`.
   Si la ruta exige identidad, va en `protected()`, y `main.rs` la envuelve con
   `iam.protect(…)`. El handler lee `edge_http::AuthenticatedAccount`, nunca un tipo
   de `iam`.

## Antes de terminar

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
