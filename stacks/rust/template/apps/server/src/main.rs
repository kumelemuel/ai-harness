//! Composition root: el único lugar que conoce implementaciones (HEX-2).
//!
//! Cablea, no implementa: lee la configuración (`config`), construye cada
//! contexto en su módulo (`contexts/{ctx}.rs`) y compone sus rutas aquí.

mod config;
mod contexts;
mod panics;

use axum::Router;
use config::Config;
use infrastructure_stderr::StderrFaultReporterAdapter;
use kernel::FaultReporter;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let config = Config::from_lookup(|name| std::env::var(name).ok()).unwrap_or_else(|error| {
        eprintln!("configuración inválida: {error}");
        std::process::exit(1);
    });
    let faults: Arc<dyn FaultReporter> = Arc::new(StderrFaultReporterAdapter);

    let iam = contexts::iam::api(&config, faults.clone());
    // Un error de arranque no es una falla de una petición: a stderr y termina,
    // como la configuración (el `FaultReporter` es del manejador global).
    let communities = contexts::communities::api(&config.communities_store, faults.clone())
        .await
        .unwrap_or_else(|fault| {
            eprintln!(
                "no se pudo abrir la persistencia de communities: {}",
                fault.detail()
            );
            std::process::exit(1);
        });

    // `iam` protege las rutas de los demás contextos sin que dependan de él.
    let protected = iam.protect(communities.protected());

    let app = panics::catch_panics(Router::new().merge(protected), faults);

    let listener = tokio::net::TcpListener::bind(&config.bind_address)
        .await
        .expect("invariante: la dirección de escucha está disponible");

    eprintln!("listening on {}", config.bind_address);
    axum::serve(listener, app)
        .await
        .expect("invariante: el servidor no termina con error");
}
