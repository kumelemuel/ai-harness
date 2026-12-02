//! El archivo que define `UnexpectedProblem`: su 500 es el de `unexpected`, que
//! reporta el `Fault`. No cuenta.
pub struct UnexpectedProblem;

pub fn internal() -> axum::http::StatusCode {
    axum::http::StatusCode::INTERNAL_SERVER_ERROR
}
