use super::{
    CheckCommunitySlugAvailabilityError, CheckCommunitySlugAvailabilityField,
    CheckCommunitySlugAvailabilityQuery, CheckCommunitySlugAvailabilityResponse,
};
use crate::errors::Validation;
use crate::ports::inbound::CheckCommunitySlugAvailabilityUseCase;
use crate::ports::outbound::CommunityRepository;
use communities_domain::value_objects::CommunitySlug;
use kernel::{BoxFuture, Failure};
use std::sync::Arc;

/// Orquesta (HEX-7): valida el slug y pregunta al repositorio.
pub struct CheckCommunitySlugAvailabilityHandler {
    communities: Arc<dyn CommunityRepository>,
}

impl CheckCommunitySlugAvailabilityHandler {
    pub fn new(communities: Arc<dyn CommunityRepository>) -> Self {
        Self { communities }
    }
}

type Outcome =
    Result<CheckCommunitySlugAvailabilityResponse, Failure<CheckCommunitySlugAvailabilityError>>;

impl CheckCommunitySlugAvailabilityUseCase for CheckCommunitySlugAvailabilityHandler {
    fn execute(&self, query: CheckCommunitySlugAvailabilityQuery) -> BoxFuture<'_, Outcome> {
        Box::pin(async move {
            let slug = CommunitySlug::new(query.slug).map_err(|_| {
                Failure::expected(Validation {
                    field: CheckCommunitySlugAvailabilityField::Slug,
                })
            })?;

            // `None` es "libre" (ERR-1): ni aquí ni en el puerto es un error.
            let taken = self.communities.find_by_slug(&slug).await?.is_some();

            Ok(CheckCommunitySlugAvailabilityResponse {
                slug: slug.as_str().to_string(),
                available: !taken,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeCommunityAdapter, block_on};
    use communities_domain::Community;
    use communities_domain::value_objects::{CommunityId, CommunityName, CommunitySlug, OwnerId};

    fn handler(repository: &Arc<FakeCommunityAdapter>) -> CheckCommunitySlugAvailabilityHandler {
        CheckCommunitySlugAvailabilityHandler::new(repository.clone())
    }

    fn query(slug: &str) -> CheckCommunitySlugAvailabilityQuery {
        CheckCommunitySlugAvailabilityQuery { slug: slug.into() }
    }

    fn taken(repository: &FakeCommunityAdapter, slug: &str) {
        let (community, _) = Community::create(
            CommunityId::new("c-1".into()),
            OwnerId::new("alice".into()),
            CommunitySlug::new(slug.into()).expect("invariante: slug de prueba"),
            CommunityName::new("Rust Chile".into()).expect("invariante: nombre de prueba"),
            true,
        )
        .take_events();
        block_on(repository.insert(&community)).expect("invariante: fake sano");
    }

    #[test]
    fn a_free_slug_is_available() {
        let repository = Arc::new(FakeCommunityAdapter::empty());

        let response = block_on(handler(&repository).execute(query("rust-chile")));

        assert!(
            matches!(&response, Ok(r) if r.slug == "rust-chile" && r.available),
            "{response:?}"
        );
    }

    /// El slug de la respuesta es el normalizado, el que se guardaría.
    #[test]
    fn answers_with_the_normalized_slug() {
        let repository = Arc::new(FakeCommunityAdapter::empty());

        let response = block_on(handler(&repository).execute(query(" Rust-Chile ")));

        assert!(
            matches!(&response, Ok(r) if r.slug == "rust-chile" && r.available),
            "{response:?}"
        );
    }

    /// El mismo hecho que en `CreateCommunity` es `Conflict`, aquí es la
    /// respuesta (ERR-2): no es un error.
    #[test]
    fn a_taken_slug_is_unavailable_not_an_error() {
        let repository = Arc::new(FakeCommunityAdapter::empty());
        taken(&repository, "rust-chile");

        let response = block_on(handler(&repository).execute(query("rust-chile")));

        assert!(
            matches!(&response, Ok(r) if r.slug == "rust-chile" && !r.available),
            "{response:?}"
        );
    }

    #[test]
    fn invalid_slug_is_a_validation_error() {
        let repository = Arc::new(FakeCommunityAdapter::empty());

        let result = block_on(handler(&repository).execute(query("no spaces")));

        assert!(matches!(
            result,
            Err(Failure::Expected(
                CheckCommunitySlugAvailabilityError::Validation(Validation {
                    field: CheckCommunitySlugAvailabilityField::Slug
                })
            ))
        ));
    }

    #[test]
    fn fails_with_unexpected_when_find_by_slug_fails() {
        let repository = Arc::new(FakeCommunityAdapter::failing());

        let result = block_on(handler(&repository).execute(query("rust-chile")));

        assert!(matches!(result, Err(Failure::Unexpected(_))));
    }
}
