//! err_4_extensions_are_checked_in_layered_contexts: el borde también.
use axum::Extension;

pub async fn guard(Extension(limit): Extension<u32>) -> u32 {
    limit
}

/// En el borde, fuera del archivo de `UnexpectedProblem`: un 500 sin reporte.
pub fn internal() -> axum::http::StatusCode {
    axum::http::StatusCode::INTERNAL_SERVER_ERROR
}

pub mod problem;
