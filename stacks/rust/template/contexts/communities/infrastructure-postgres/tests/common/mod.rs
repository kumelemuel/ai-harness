//! Postgres de prueba para los tests de este crate (necesitan Docker).
//!
//! Un solo contenedor `postgres:16-alpine`, **reutilizado entre corridas**
//! (`ReuseDirective::Always`): el contenedor vive en un `static`, que Rust
//! nunca destruye, así que sin reutilizarlo quedaría uno por corrida. Queda
//! corriendo al terminar; se borra con
//! `docker rm -f $(docker ps -aq --filter label=org.testcontainers.managed-by=testcontainers)`.
//! En el CI, el runner se descarta.
//!
//! Cada caso usa una base nueva (`test_{segundos}_{pid}_{n}`): los casos
//! corren en paralelo y repiten slugs. Al levantar el servidor se borran las
//! bases de prueba de más de una hora, que dejaron corridas anteriores.

use sqlx::{Connection, PgConnection};
use std::future::Future;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use testcontainers::{ImageExt, ReuseDirective};
use testcontainers_modules::postgres::Postgres;
use testcontainers_modules::testcontainers::ContainerAsync;
use testcontainers_modules::testcontainers::runners::AsyncRunner;
use tokio::sync::OnceCell;

/// La versión que se despliega (ADR 0001).
const POSTGRES_TAG: &str = "16-alpine";
const STALE_SECONDS: u64 = 60 * 60;

/// Runtime compartido de varios hilos: el caso concurrente llama a `run`
/// desde varios hilos a la vez, y el pool vive en este runtime.
pub fn on_runtime<F: Future>(future: F) -> F::Output {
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

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("invariante: el reloj está después de 1970")
        .as_secs()
}

async fn admin(server: &str) -> PgConnection {
    PgConnection::connect(&format!("{server}/postgres"))
        .await
        .expect("invariante: el servidor de prueba acepta conexiones")
}

/// Bases de prueba de corridas anteriores, de más de una hora.
async fn drop_stale_databases(server: &str) {
    let mut connection = admin(server).await;
    let names: Vec<String> =
        sqlx::query_scalar("SELECT datname FROM pg_database WHERE datname LIKE 'test\\_%'")
            .fetch_all(&mut connection)
            .await
            .expect("invariante: el servidor de prueba lista sus bases");
    let cutoff = now_seconds().saturating_sub(STALE_SECONDS);
    for name in names {
        let created = name
            .split('_')
            .nth(1)
            .and_then(|seconds| seconds.parse::<u64>().ok());
        if created.is_some_and(|seconds| seconds < cutoff) {
            sqlx::query(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"))
                .execute(&mut connection)
                .await
                .expect("invariante: el servidor de prueba borra bases viejas");
        }
    }
}

/// URL del servidor del contenedor reutilizado.
async fn server_url() -> &'static str {
    static CONTAINER: OnceCell<(ContainerAsync<Postgres>, String)> = OnceCell::const_new();
    let (_container, url) = CONTAINER
        .get_or_init(|| async {
            let container = Postgres::default()
                .with_tag(POSTGRES_TAG)
                .with_reuse(ReuseDirective::Always)
                .start()
                .await
                .expect("invariante: Docker levanta el contenedor de Postgres");
            let port = container
                .get_host_port_ipv4(5432)
                .await
                .expect("invariante: el contenedor expone el puerto de Postgres");
            let url = format!("postgres://postgres:postgres@127.0.0.1:{port}");
            drop_stale_databases(&url).await;
            (container, url)
        })
        .await;
    url
}

/// Una base vacía para un caso, en el servidor compartido.
pub async fn fresh_database() -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let server = server_url().await;
    let name = format!(
        "test_{}_{}_{}",
        now_seconds(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    sqlx::query(&format!("CREATE DATABASE {name}"))
        .execute(&mut admin(server).await)
        .await
        .expect("invariante: el servidor de prueba crea bases");
    format!("{server}/{name}")
}
