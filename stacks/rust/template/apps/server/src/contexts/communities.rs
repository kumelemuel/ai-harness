use crate::config::Store;
use communities_api::CommunitiesApi;
use communities_application::commands::create_community::CreateCommunityHandler;
use communities_application::ports::outbound::CommunityRepository;
use communities_application::queries::check_community_slug_availability::CheckCommunitySlugAvailabilityHandler;
use communities_application::subscribers::RecordCommunityHistorySubscriber;
use communities_infrastructure::{
    InMemoryCommunityAdapter, InMemoryCommunityHistoryAdapter, InProcessCommunityEventAdapter,
    NoOpModerationAdapter,
};
use communities_infrastructure_postgres::PostgresCommunityAdapter;
use infrastructure_uuid::UuidIdGeneratorAdapter;
use kernel::{Fault, FaultReporter};
use std::sync::Arc;

/// Elige el adaptador del repositorio por configuración (`COMMUNITIES_STORE`).
/// Un `Fault` aquí es de arranque: lo informa `main`.
pub async fn api(store: &Store, faults: Arc<dyn FaultReporter>) -> Result<CommunitiesApi, Fault> {
    let repository: Arc<dyn CommunityRepository> = match store {
        Store::Memory => Arc::new(InMemoryCommunityAdapter::default()),
        Store::Postgres { url } => Arc::new(PostgresCommunityAdapter::connect(url).await?),
    };
    // Sin servicio de moderación real todavía: aprueba todo.
    let moderation = Arc::new(NoOpModerationAdapter);
    let ids = Arc::new(UuidIdGeneratorAdapter);
    // Reacciones a los eventos de `communities`, en orden de registro.
    let history = Arc::new(InMemoryCommunityHistoryAdapter::default());
    let events = Arc::new(InProcessCommunityEventAdapter::new(vec![Arc::new(
        RecordCommunityHistorySubscriber::new(history),
    )]));

    Ok(CommunitiesApi {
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
    })
}
