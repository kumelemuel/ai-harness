//! Batería de contrato de `CommunityRepository` contra PostgreSQL en un
//! contenedor (PER-3, PER-4). Necesita Docker, así que va ignorada: `cargo
//! test` la informa y el CI la corre con
//! `cargo test -p communities-infrastructure-postgres -- --ignored`.
//!
//! Un contenedor por proceso, en un runtime compartido de varios hilos (el
//! caso concurrente llama a `run` desde varios hilos a la vez), y una base
//! nueva por caso: los casos corren en paralelo y repiten slugs.

use communities_infrastructure_postgres::PostgresCommunityAdapter;
use sqlx::Connection;
use std::future::Future;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use testcontainers_modules::postgres::Postgres;
use testcontainers_modules::testcontainers::ContainerAsync;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use tokio::sync::OnceCell;

fn on_runtime<F: Future>(future: F) -> F::Output {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("invariante: el runtime de los tests arranca")
        })
        .block_on(future)
}

/// URL del servidor del contenedor, que se levanta una vez por proceso.
async fn server_url() -> String {
    static CONTAINER: OnceCell<ContainerAsync<Postgres>> = OnceCell::const_new();
    let container = CONTAINER
        .get_or_init(|| async {
            Postgres::default()
                .start()
                .await
                .expect("invariante: Docker levanta el contenedor de Postgres")
        })
        .await;
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("invariante: el contenedor expone el puerto de Postgres");
    format!("postgres://postgres:postgres@127.0.0.1:{port}")
}

/// Una base vacía para un caso, en el servidor compartido.
async fn fresh_database() -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let server = server_url().await;
    let name = format!(
        "test_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let mut admin = sqlx::PgConnection::connect(&format!("{server}/postgres"))
        .await
        .expect("invariante: el servidor de prueba acepta conexiones");
    sqlx::query(&format!("CREATE DATABASE {name}"))
        .execute(&mut admin)
        .await
        .expect("invariante: el servidor de prueba crea bases");
    format!("{server}/{name}")
}

communities_application::community_repository_contract! {
    new_adapter: PostgresCommunityAdapter::connect(&fresh_database().await)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra"),
    run: on_runtime,
    attributes: [ignore = "necesita Docker: cargo test -p communities-infrastructure-postgres -- --ignored"],
}
