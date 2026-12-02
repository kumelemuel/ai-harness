//! err_4_extensions_are_checked_in_layered_contexts: el borde también.
use axum::Extension;

pub async fn guard(Extension(limit): Extension<u32>) -> u32 {
    limit
}
