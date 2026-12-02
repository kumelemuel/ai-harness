//! Un adaptador driven lee el 500 de un tercero para traducirlo (ERR-3): no lo
//! produce. La regla del 500 no revisa infrastructure.
pub fn unavailable(status: axum::http::StatusCode) -> bool {
    status == axum::http::StatusCode::INTERNAL_SERVER_ERROR
}
