use crate::{CommunitiesApi, codes};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use communities_application::commands::create_community::{
    CreateCommunityCommand, CreateCommunityError, CreateCommunityField, CreateCommunityResource,
    CreateCommunityResponse,
};
use communities_application::errors::{
    Conflict, ContentRejected, DependencyUnavailable, Validation,
};
use edge_http::{AuthenticatedAccount, Problem, unexpected};
use kernel::Failure;
use serde::{Deserialize, Serialize};

/// Vocabulario de transporte (HEX-6): `{Caso}HttpRequest` / `{Caso}HttpResponse`.
#[derive(Debug, Deserialize)]
pub struct CreateCommunityHttpRequest {
    pub slug: String,
    pub name: String,
    pub is_public: bool,
}

#[derive(Debug, Serialize)]
pub struct CreateCommunityHttpResponse {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub is_public: bool,
}

impl From<CreateCommunityResponse> for CreateCommunityHttpResponse {
    fn from(response: CreateCommunityResponse) -> Self {
        Self {
            id: response.id,
            slug: response.slug,
            name: response.name,
            is_public: response.is_public,
        }
    }
}

pub(crate) async fn handle(
    State(api): State<CommunitiesApi>,
    identity: Option<Extension<AuthenticatedAccount>>,
    Json(body): Json<CreateCommunityHttpRequest>,
) -> Response {
    let Some(Extension(identity)) = identity else {
        return Problem::unauthorized().into_response();
    };

    let command = CreateCommunityCommand {
        owner_id: identity.account_id,
        slug: body.slug,
        name: body.name,
        is_public: body.is_public,
    };

    // `fold` exhaustivo del contrato hacia el transporte (ERR-4).
    match api.create_community.execute(command).await {
        Ok(response) => (
            StatusCode::CREATED,
            Json(CreateCommunityHttpResponse::from(response)),
        )
            .into_response(),
        Err(Failure::Expected(error)) => match error {
            CreateCommunityError::Validation(leaf) => validation(&leaf),
            CreateCommunityError::Conflict(leaf) => conflict(&leaf),
            CreateCommunityError::ContentRejected(leaf) => content_rejected(&leaf),
            CreateCommunityError::DependencyUnavailable(leaf) => dependency_unavailable(&leaf),
        }
        .into_response(),
        Err(Failure::Unexpected(fault)) => unexpected(&fault, api.faults.as_ref())
            .with_code(codes::INTERNAL_ERROR)
            .into_response(),
    }
}

/// Nombre del campo en la petición HTTP: vocabulario de transporte.
fn field_name(field: CreateCommunityField) -> &'static str {
    match field {
        CreateCommunityField::Slug => "slug",
        CreateCommunityField::Name => "name",
    }
}

/// Un helper por hoja (ERR-4). Un código por campo, sin comodín: un campo que
/// el borde no conoce es un defecto del servidor, no del cliente, y no compila.
/// El enum es el de este caso de uso: solo los campos que emite, sin brazos de
/// más.
fn validation(leaf: &Validation<CreateCommunityField>) -> Problem {
    let code = match leaf.field {
        CreateCommunityField::Slug => codes::INVALID_COMMUNITY_SLUG,
        CreateCommunityField::Name => codes::INVALID_COMMUNITY_NAME,
    };
    Problem::validation(format!("invalid field: {}", field_name(leaf.field))).with_code(code)
}

fn conflict(leaf: &Conflict<CreateCommunityResource>) -> Problem {
    match leaf.resource {
        CreateCommunityResource::Community => {
            Problem::conflict("community already exists").with_code(codes::SLUG_ALREADY_EXISTS)
        }
    }
}

fn content_rejected(leaf: &ContentRejected<CreateCommunityField>) -> Problem {
    Problem::content_rejected(format!(
        "{} rejected: {}",
        field_name(leaf.field),
        leaf.reason
    ))
    .with_code(codes::CONTENT_REJECTED)
}

/// Sin el nombre de la dependencia en la respuesta: es un detalle interno.
fn dependency_unavailable(_leaf: &DependencyUnavailable) -> Problem {
    Problem::dependency_unavailable().with_code(codes::DEPENDENCY_UNAVAILABLE)
}
