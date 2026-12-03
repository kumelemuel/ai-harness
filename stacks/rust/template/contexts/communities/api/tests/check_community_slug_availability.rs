#![allow(clippy::unwrap_used)] // crate de test: un unwrap fallido es el test fallando.

//! Tests del endpoint (TDD-2) con un caso de uso stub: `api` se prueba sin
//! dominio ni infraestructura.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use communities_api::CommunitiesApi;
use communities_application::commands::create_community::{
    CreateCommunityCommand, CreateCommunityError, CreateCommunityResponse,
};
use communities_application::errors::Validation;
use communities_application::ports::inbound::{
    CheckCommunitySlugAvailabilityUseCase, CreateCommunityUseCase,
};
use communities_application::queries::check_community_slug_availability::{
    CheckCommunitySlugAvailabilityError, CheckCommunitySlugAvailabilityField,
    CheckCommunitySlugAvailabilityQuery, CheckCommunitySlugAvailabilityResponse,
};
use edge_http::AuthenticatedAccount;
use kernel::{BoxFuture, Failure, Fault, FaultReporter};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

type Outcome =
    Result<CheckCommunitySlugAvailabilityResponse, Failure<CheckCommunitySlugAvailabilityError>>;

/// Registra la consulta que le llega y responde lo que se le dio.
struct SpyCheckCommunitySlugAvailabilityUseCase {
    outcome: fn() -> Outcome,
    received: Mutex<Vec<String>>,
}

impl CheckCommunitySlugAvailabilityUseCase for SpyCheckCommunitySlugAvailabilityUseCase {
    fn execute(&self, query: CheckCommunitySlugAvailabilityQuery) -> BoxFuture<'_, Outcome> {
        self.received.lock().unwrap().push(query.slug);
        let outcome = (self.outcome)();
        Box::pin(async move { outcome })
    }
}

/// Esta ruta no crea comunidades: si la llamara, el test fallaría con 500.
struct StubCreateCommunityUseCase;

impl CreateCommunityUseCase for StubCreateCommunityUseCase {
    fn execute(
        &self,
        _: CreateCommunityCommand,
    ) -> BoxFuture<'_, Result<CreateCommunityResponse, Failure<CreateCommunityError>>> {
        Box::pin(async { Err(Failure::Unexpected(Fault::new("no se crea nada aquí"))) })
    }
}

#[derive(Default)]
struct SpyFaultReporterAdapter(Mutex<Vec<String>>);

impl FaultReporter for SpyFaultReporterAdapter {
    fn report(&self, fault: &Fault) {
        self.0.lock().unwrap().push(fault.detail().to_string());
    }
}

async fn get(outcome: fn() -> Outcome) -> (StatusCode, String, Vec<String>) {
    let use_case = Arc::new(SpyCheckCommunitySlugAvailabilityUseCase {
        outcome,
        received: Mutex::new(Vec::new()),
    });
    let app = CommunitiesApi {
        create_community: Arc::new(StubCreateCommunityUseCase),
        check_community_slug_availability: use_case.clone(),
        faults: Arc::new(SpyFaultReporterAdapter::default()),
    }
    .protected();

    // En producción la inserta el middleware de `iam-api`; el caso de uso no la usa.
    let request = Request::get("/communities/slug-availability?slug=rust-chile")
        .extension(AuthenticatedAccount {
            account_id: "alice".into(),
        })
        .body(Body::empty())
        .unwrap();

    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let received = use_case.received.lock().unwrap().clone();
    (status, String::from_utf8(bytes.to_vec()).unwrap(), received)
}

#[tokio::test]
async fn a_taken_slug_returns_200_unavailable() {
    let (status, body, received) = get(|| {
        Ok(CheckCommunitySlugAvailabilityResponse {
            slug: "rust-chile".into(),
            available: false,
        })
    })
    .await;

    assert_eq!(status, StatusCode::OK);
    assert!(body.contains(r#""slug":"rust-chile""#), "{body}");
    assert!(body.contains(r#""available":false"#), "{body}");
    assert_eq!(
        received,
        ["rust-chile"],
        "la query string llega al caso de uso"
    );
}

#[tokio::test]
async fn an_invalid_slug_returns_400_with_its_code() {
    let (status, body, _) = get(|| {
        Err(Failure::expected(Validation {
            field: CheckCommunitySlugAvailabilityField::Slug,
        }))
    })
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body.contains(r#""code":"COMMUNITIES_INVALID_COMMUNITY_SLUG""#),
        "{body}"
    );
}

#[tokio::test]
async fn an_unexpected_failure_returns_500() {
    let (status, body, _) = get(|| Err(Failure::Unexpected(Fault::new("db down")))).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(body.contains(r#""code":"INTERNAL_ERROR""#), "{body}");
}
