//! Un adaptador bloqueante bajo un runtime real (RS-3).
//!
//! Un adaptador que hace trabajo bloqueante o de CPU (un hasher como Argon2,
//! un driver síncrono) lo saca del executor con `tokio::task::spawn_blocking`
//! dentro de su `BoxFuture`, y convierte el `JoinError` en `Fault` (árbol B).
//! `spawn_blocking` necesita un runtime de tokio, así que su batería no corre
//! con `block_on` (sin runtime): corre con `run: on_tokio`.
//!
//! Aquí el trabajo bloqueante es el del adaptador en memoria, para que el
//! ejemplo compile sin dependencias nuevas. La receta con Argon2 está en el
//! README del stack ("Adaptador bloqueante").

use communities_application::ports::outbound::CommunityRepository;
use communities_application::testing::block_on;
use communities_domain::Community;
use communities_domain::value_objects::CommunitySlug;
use communities_infrastructure::InMemoryCommunityAdapter;
use kernel::{BoxFuture, Fault};
use std::future::Future;
use std::sync::Arc;

/// Corre un future en un runtime de tokio real, de un hilo.
fn on_tokio<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("invariante: el runtime de tokio de los tests arranca")
        .block_on(future)
}

/// `spawn_blocking` devuelve `Err(JoinError)` si la tarea entra en pánico o se
/// cancela: una falla técnica, árbol B.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Fault> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Fault::new(format!("tarea bloqueante: {error}")))
}

/// Doble de `CommunityRepository` que hace su trabajo en el pool bloqueante (el
/// nombre lo fija TDD-2: `{Prefijo}{Concepto}Adapter`).
#[derive(Default)]
struct FakeCommunityAdapter {
    inner: Arc<InMemoryCommunityAdapter>,
    failing: bool,
}

impl FakeCommunityAdapter {
    /// Simula una falla técnica no declarada (árbol B).
    fn failing() -> Self {
        Self {
            failing: true,
            ..Self::default()
        }
    }
}

impl CommunityRepository for FakeCommunityAdapter {
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a CommunitySlug,
    ) -> BoxFuture<'a, Result<Option<Community>, Fault>> {
        // `spawn_blocking` pide `'static`: se clona lo prestado.
        let (inner, slug, failing) = (self.inner.clone(), slug.clone(), self.failing);
        Box::pin(async move {
            if failing {
                return Err(Fault::new("fake repository outage"));
            }
            blocking(move || block_on(inner.find_by_slug(&slug))).await?
        })
    }

    fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<(), Fault>> {
        let (inner, community, failing) = (self.inner.clone(), community.clone(), self.failing);
        Box::pin(async move {
            if failing {
                return Err(Fault::new("fake repository outage"));
            }
            blocking(move || block_on(inner.save(&community))).await?
        })
    }
}

communities_application::community_repository_contract! {
    new_adapter: FakeCommunityAdapter::default(),
    run: on_tokio,
}

#[test]
fn a_blocking_adapter_needs_a_runtime() {
    // Sin runtime, `spawn_blocking` entra en pánico: por eso `run: on_tokio`.
    let adapter = FakeCommunityAdapter::default();
    let slug = CommunitySlug::new("rust-chile".into()).expect("invariante: slug de prueba");
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        block_on(adapter.find_by_slug(&slug))
    }));
    assert!(outcome.is_err());
}

#[test]
fn a_failing_blocking_adapter_is_a_fault() {
    let adapter = FakeCommunityAdapter::failing();
    let slug = CommunitySlug::new("rust-chile".into()).expect("invariante: slug de prueba");
    assert!(on_tokio(adapter.find_by_slug(&slug)).is_err());
}
