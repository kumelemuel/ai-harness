//! Postgres de prueba para los tests de este crate (van con `#[ignore]`).
//!
//! La base la levanta quien corre los tests, y su URL llega en
//! `TEST_DATABASE_URL` (sin el nombre de la base): en el CI, el servicio
//! `postgres:16-alpine` del job `rust-containers`; en local, por ejemplo,
//!
//! ```sh
//! docker run --rm -d --name communities-test-db -p 5432:5432 \
//!   -e POSTGRES_PASSWORD=postgres postgres:16-alpine
//! until docker exec communities-test-db pg_isready -q -U postgres; do sleep 1; done
//! TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432 \
//!   cargo test -p communities-infrastructure-postgres -- --ignored
//! docker stop communities-test-db
//! ```
//!
//! Sin la variable, cada test falla con este mismo mensaje: nunca se salta en
//! silencio. Cada caso usa una base nueva
//! (`communities_test_{segundos}_{pid}_{n}`): los casos corren en paralelo y
//! repiten slugs. Al primer uso de cada proceso se borran las bases de más de
//! una hora con exactamente esa forma, las que dejaron corridas anteriores; una
//! base ajena del mismo servidor no tiene ese prefijo y no se toca. Aun así,
//! la URL debería ser un servidor solo para pruebas.

use sqlx::{Connection, PgConnection};
use std::future::Future;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::OnceCell;

const URL_VARIABLE: &str = "TEST_DATABASE_URL";
/// Prefijo de las bases que crea esta batería: la limpieza solo toca esas.
const PREFIX: &str = "communities_test_";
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
        .unwrap_or_else(|error| {
            panic!("invariante: el Postgres de {URL_VARIABLE} acepta conexiones ({error})")
        })
}

/// Bases de prueba de corridas anteriores, de más de una hora.
async fn drop_stale_databases(server: &str) {
    let mut connection = admin(server).await;
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT datname FROM pg_database WHERE datname LIKE 'communities\\_test\\_%'",
    )
    .fetch_all(&mut connection)
    .await
    .expect("invariante: el servidor de prueba lista sus bases");
    let cutoff = now_seconds().saturating_sub(STALE_SECONDS);
    for name in names {
        // Exactamente `{PREFIX}{segundos}_{pid}_{n}`, los tres números.
        let parts: Option<Vec<u64>> = name
            .strip_prefix(PREFIX)
            .map(|rest| rest.split('_').map(|p| p.parse::<u64>().ok()).collect())
            .and_then(|parts: Option<Vec<u64>>| parts.filter(|p| p.len() == 3));
        if parts.is_some_and(|p| p[0] < cutoff) {
            sqlx::query(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"))
                .execute(&mut connection)
                .await
                .expect("invariante: el servidor de prueba borra bases viejas");
        }
    }
}

/// URL del servidor de prueba, una vez por proceso.
async fn server_url() -> &'static str {
    static SERVER: OnceCell<String> = OnceCell::const_new();
    SERVER
        .get_or_init(|| async {
            let url = std::env::var(URL_VARIABLE).unwrap_or_else(|_| {
                panic!(
                    "invariante: falta {URL_VARIABLE}. Levanta Postgres (`docker run --rm -d -p \
                     5432:5432 -e POSTGRES_PASSWORD=postgres postgres:16-alpine`) y exporta \
                     {URL_VARIABLE}=postgres://postgres:postgres@127.0.0.1:5432 \
                     (tests/common/mod.rs)"
                )
            });
            let url = url.trim_end_matches('/').to_string();
            drop_stale_databases(&url).await;
            url
        })
        .await
}

/// Una base vacía para un caso, en el servidor de prueba.
pub async fn fresh_database() -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let server = server_url().await;
    let name = format!(
        "{PREFIX}{}_{}_{}",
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
