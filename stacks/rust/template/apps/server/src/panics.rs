//! Manejador global del árbol B para los pánicos (ERR-4, RS-2).

use axum::Router;
use axum::response::IntoResponse;
use edge_http::unexpected;
use kernel::{Fault, FaultReporter};
use std::any::Any;
use std::sync::Arc;
use tower_http::catch_panic::CatchPanicLayer;

/// `code` del 500 de un pánico: el mismo que `codes::INTERNAL_ERROR` del 500
/// de cada contexto.
const INTERNAL_ERROR: &str = "INTERNAL_ERROR";

/// Última red del árbol B: un `panic!` (un invariante roto) responde el 500
/// de `unexpected` en lugar de cortar la conexión, y su mensaje va al
/// `FaultReporter`, nunca al cliente (ERR-4).
pub fn catch_panics(router: Router, reporter: Arc<dyn FaultReporter>) -> Router {
    router.layer(CatchPanicLayer::custom(
        move |payload: Box<dyn Any + Send + 'static>| {
            let fault = Fault::new(format!(
                "panic while handling a request: {}",
                panic_message(payload.as_ref())
            ));
            unexpected(&fault, reporter.as_ref())
                .with_code(INTERNAL_ERROR)
                .into_response()
        },
    ))
}

fn panic_message(payload: &(dyn Any + Send)) -> &str {
    if let Some(message) = payload.downcast_ref::<&'static str>() {
        message
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message
    } else {
        "non-string panic payload"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::header::CONTENT_TYPE;
    use axum::http::{Request, StatusCode};
    use axum::routing::get;
    use kernel::Fault;
    use std::sync::Mutex;
    use tower::ServiceExt;

    /// Lo único que el cliente ve de un pánico: el 500 de `unexpected`, sin
    /// `detail`.
    const UNEXPECTED_PROBLEM: &str = r#"{"type":"/problems/unexpected","title":"Unexpected error","status":500,"code":"INTERNAL_ERROR"}"#;

    #[derive(Default)]
    struct SpyFaultReporterAdapter(Mutex<Vec<String>>);

    impl FaultReporter for SpyFaultReporterAdapter {
        fn report(&self, fault: &Fault) {
            self.0
                .lock()
                .expect("invariante: ningún test entra en pánico con el lock")
                .push(fault.detail().to_string());
        }
    }

    /// `/panic` hace pánico con un literal (`&str`); `/formatted`, con un
    /// mensaje formateado (`String`); `/opaque`, con un valor que no es texto.
    async fn panic_through(
        reporter: Arc<SpyFaultReporterAdapter>,
        uri: &str,
    ) -> axum::response::Response {
        let router = Router::new()
            .route(
                "/panic",
                get(|| async {
                    panic!("invariante: boom");
                    #[allow(unreachable_code)]
                    ""
                }),
            )
            .route(
                "/opaque",
                get(|| async {
                    std::panic::panic_any(42_u8);
                    #[allow(unreachable_code)]
                    ""
                }),
            )
            .route(
                "/formatted",
                get(|| async {
                    let what = "boom";
                    panic!("invariante: {what} formateado");
                    #[allow(unreachable_code)]
                    ""
                }),
            );
        let request = Request::builder()
            .uri(uri)
            .body(Body::empty())
            .expect("invariante: la petición de prueba es válida");
        catch_panics(router, reporter)
            .oneshot(request)
            .await
            .expect("invariante: el router no falla")
    }

    #[tokio::test]
    async fn err_4_a_panic_answers_the_unexpected_problem() {
        let response = panic_through(Arc::new(SpyFaultReporterAdapter::default()), "/panic").await;

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            response.headers()[CONTENT_TYPE],
            edge_http::CONTENT_TYPE_PROBLEM
        );
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("invariante: el cuerpo se lee");
        assert_eq!(String::from_utf8_lossy(&body), UNEXPECTED_PROBLEM);
    }

    async fn reported_after(uri: &str) -> Vec<String> {
        let reporter = Arc::new(SpyFaultReporterAdapter::default());
        panic_through(reporter.clone(), uri).await;
        reporter
            .0
            .lock()
            .expect("invariante: ningún test entra en pánico con el lock")
            .clone()
    }

    #[tokio::test]
    async fn err_4_a_panic_is_reported_with_its_message() {
        assert_eq!(
            reported_after("/panic").await,
            ["panic while handling a request: invariante: boom"]
        );
    }

    #[tokio::test]
    async fn err_4_a_formatted_panic_is_reported_with_its_message() {
        assert_eq!(
            reported_after("/formatted").await,
            ["panic while handling a request: invariante: boom formateado"]
        );
    }

    #[tokio::test]
    async fn err_4_a_non_string_panic_is_reported() {
        assert_eq!(
            reported_after("/opaque").await,
            ["panic while handling a request: non-string panic payload"]
        );
    }
}
