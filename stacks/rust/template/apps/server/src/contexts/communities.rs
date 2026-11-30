use communities_api::CommunitiesApi;
use communities_application::commands::create_community::CreateCommunityHandler;
use communities_application::queries::check_community_slug_availability::CheckCommunitySlugAvailabilityHandler;
use communities_application::subscribers::RecordCommunityHistorySubscriber;
use communities_infrastructure::{
    InMemoryCommunityAdapter, InMemoryCommunityHistoryAdapter, InProcessCommunityEventAdapter,
    NoOpModerationAdapter,
};
use infrastructure_uuid::UuidIdGeneratorAdapter;
use kernel::FaultReporter;
use std::sync::Arc;

pub fn api(faults: Arc<dyn FaultReporter>) -> CommunitiesApi {
    let repository = Arc::new(InMemoryCommunityAdapter::default());
    // Sin servicio de moderación real todavía: aprueba todo.
    let moderation = Arc::new(NoOpModerationAdapter);
    let ids = Arc::new(UuidIdGeneratorAdapter);
    // Reacciones a los eventos de `communities`, en orden de registro.
    let history = Arc::new(InMemoryCommunityHistoryAdapter::default());
    let events = Arc::new(InProcessCommunityEventAdapter::new(vec![Arc::new(
        RecordCommunityHistorySubscriber::new(history),
    )]));

    CommunitiesApi {
        create_community: Arc::new(CreateCommunityHandler::new(
            repository.clone(),
            moderation,
            ids,
            events,
        )),
        check_community_slug_availability: Arc::new(CheckCommunitySlugAvailabilityHandler::new(
            repository,
        )),
        faults,
    }
}
