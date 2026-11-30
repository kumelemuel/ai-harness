use crate::queries::check_community_slug_availability::{
    CheckCommunitySlugAvailabilityError, CheckCommunitySlugAvailabilityQuery,
    CheckCommunitySlugAvailabilityResponse,
};
use kernel::{BoxFuture, Failure};

/// Puerto entrante (HEX-4): un caso de uso, un método.
pub trait CheckCommunitySlugAvailabilityUseCase: Send + Sync {
    fn execute(
        &self,
        query: CheckCommunitySlugAvailabilityQuery,
    ) -> BoxFuture<
        '_,
        Result<
            CheckCommunitySlugAvailabilityResponse,
            Failure<CheckCommunitySlugAvailabilityError>,
        >,
    >;
}
