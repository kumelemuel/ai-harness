//! La batería de contrato acepta atributos para todos sus tests.
//!
//! Un adaptador con IO real (una base en un contenedor) corre su batería como
//! `#[ignore]`: `cargo test` no la ejecuta y la informa como ignorada, y el CI
//! la corre con `-- --ignored` donde hay Docker (README del stack,
//! «Persistencia»). Aquí la usa el adaptador en memoria, para que el ejemplo
//! compile sin drivers: `cargo test -p communities-infrastructure -- --ignored`
//! la ejecuta.

use communities_application::testing::block_on;
use communities_infrastructure::InMemoryCommunityAdapter;

communities_application::community_repository_contract! {
    // `new_adapter` se evalúa dentro de un future: puede esperar (crear un pool,
    // preparar una base) antes de devolver el adaptador.
    new_adapter: std::future::ready(InMemoryCommunityAdapter::default()).await,
    run: block_on,
    attributes: [ignore = "ejemplo: una batería con IO real corre con --ignored"],
}
