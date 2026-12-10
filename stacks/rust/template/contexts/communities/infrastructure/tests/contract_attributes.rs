//! La batería de contrato acepta atributos para todos sus tests.
//!
//! Un adaptador con IO real (una base en un contenedor) corre su batería como
//! `#[ignore]`: `cargo test` no la ejecuta y la informa como ignorada, y el CI
//! la corre con `-- --ignored` contra la base de `TEST_DATABASE_URL` (README del
//! stack, «Persistencia»). Aquí la usa el adaptador en memoria, para que el ejemplo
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

/// Los atributos se aplican a cada test generado: con un doble que siempre
/// falla, `should_panic` hace pasar los casos que sin él fallarían. Si la
/// macro dejara de aplicarlos, estos tests fallarían.
mod attributes_reach_every_test {
    use communities_application::testing::{FakeCommunityAdapter, block_on};

    communities_application::community_repository_contract! {
        new_adapter: FakeCommunityAdapter::failing(),
        run: block_on,
        attributes: [should_panic],
    }
}

/// La batería del historial, otro `Repository`, acepta lo mismo.
mod history {
    use communities_application::testing::block_on;
    use communities_infrastructure::InMemoryCommunityHistoryAdapter;

    communities_application::community_history_repository_contract! {
        new_adapter: std::future::ready(InMemoryCommunityHistoryAdapter::default()).await,
        run: block_on,
        attributes: [ignore = "ejemplo: una batería con IO real corre con --ignored"],
    }
}
