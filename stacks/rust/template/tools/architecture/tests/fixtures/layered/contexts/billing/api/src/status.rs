//! err_4_internal_server_error_is_checked_in_layered_contexts: un 500 fuera
//! del borde no pasa por `unexpected` ni por el `FaultReporter`.
use axum::http::StatusCode;

pub fn crash() -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

pub fn by_number() -> Option<StatusCode> {
    StatusCode::from_u16(500).ok()
}

pub fn in_a_macro() -> Vec<StatusCode> {
    vec![axum::http::StatusCode::INTERNAL_SERVER_ERROR]
}

pub fn built() -> axum::http::Response<()> {
    axum::http::Response::builder()
        .status(500)
        .body(())
        .unwrap_or_default()
}

pub fn converted() -> Option<StatusCode> {
    StatusCode::try_from(500_u16).ok()
}

/// Solo en producción: se revisa.
#[cfg(not(test))]
pub fn production_only() -> StatusCode {
    StatusCode::INTERNAL_SERVER_ERROR
}

/// Otro estado: no cuenta.
pub fn fine() -> StatusCode {
    StatusCode::from_u16(502).unwrap_or(StatusCode::BAD_GATEWAY)
}

#[cfg(test)]
mod tests {
    fn _expects_500() -> axum::http::StatusCode {
        axum::http::StatusCode::INTERNAL_SERVER_ERROR
    }
}
