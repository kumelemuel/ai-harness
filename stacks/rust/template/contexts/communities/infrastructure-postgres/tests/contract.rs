//! Batería de contrato de `CommunityRepository` contra PostgreSQL en un
//! contenedor (PER-3, PER-4). Necesita Docker, así que va ignorada: `cargo
//! test` la informa y el CI la corre con
//! `cargo test -p communities-infrastructure-postgres -- --ignored`.
//! El contenedor y las bases: `common`.

mod common;

use common::{fresh_database, on_runtime};
use communities_infrastructure_postgres::PostgresCommunityAdapter;

communities_application::community_repository_contract! {
    new_adapter: PostgresCommunityAdapter::connect(&fresh_database().await)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra"),
    run: on_runtime,
    attributes: [ignore = "necesita Docker: cargo test -p communities-infrastructure-postgres -- --ignored"],
}
