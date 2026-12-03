use crate::{CommunitiesApi, codes};
use axum::Json;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use communities_application::errors::Validation;
use communities_application::queries::check_community_slug_availability::{
    CheckCommunitySlugAvailabilityError, CheckCommunitySlugAvailabilityField,
    CheckCommunitySlugAvailabilityQuery, CheckCommunitySlugAvailabilityResponse,
};
use edge_http::{Problem, unexpected};
use kernel::Failure;
use serde::{Deserialize, Serialize};

/// Vocabulario de transporte (HEX-6): los parámetros de la query string.
#[derive(Debug, Deserialize)]
pub struct CheckCommunitySlugAvailabilityHttpRequest {
    pub slug: String,
}

#[derive(Debug, Serialize)]
pub struct CheckCommunitySlugAvailabilityHttpResponse {
    pub slug: String,
    pub available: bool,
}

impl From<CheckCommunitySlugAvailabilityResponse> for CheckCommunitySlugAvailabilityHttpResponse {
    fn from(response: CheckCommunitySlugAvailabilityResponse) -> Self {
        Self {
            slug: response.slug,
            available: response.available,
        }
    }
}

/// La ruta está detrás del middleware de autenticación, como todas las de
/// `protected()`; el caso de uso no usa la identidad.
pub(crate) async fn handle(
    State(api): State<CommunitiesApi>,
    Query(request): Query<CheckCommunitySlugAvailabilityHttpRequest>,
) -> Response {
    let query = CheckCommunitySlugAvailabilityQuery { slug: request.slug };

    // `fold` exhaustivo del contrato hacia el transporte (ERR-4).
    match api.check_community_slug_availability.execute(query).await {
        Ok(response) => {
            Json(CheckCommunitySlugAvailabilityHttpResponse::from(response)).into_response()
        }
        Err(Failure::Expected(error)) => match error {
            CheckCommunitySlugAvailabilityError::Validation(leaf) => validation(&leaf),
        }
        .into_response(),
        Err(Failure::Unexpected(fault)) => unexpected(&fault, api.faults.as_ref())
            .with_code(codes::INTERNAL_ERROR)
            .into_response(),
    }
}

/// La misma hoja que en `create_community`, con el enum de este caso de uso:
/// un solo brazo, porque aquí solo llega el slug.
fn validation(leaf: &Validation<CheckCommunitySlugAvailabilityField>) -> Problem {
    match leaf.field {
        CheckCommunitySlugAvailabilityField::Slug => {
            Problem::validation("invalid field: slug").with_code(codes::INVALID_COMMUNITY_SLUG)
        }
    }
}
