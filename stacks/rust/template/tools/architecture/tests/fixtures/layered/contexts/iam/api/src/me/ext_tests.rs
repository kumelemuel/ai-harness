//! Archivo de un `#[cfg(test)] mod ext_tests;`: es código de test.
use axum::Extension;

pub fn router_for_tests(_account: Extension<super::Account>) {}
