use communities_application::ports::outbound::CommunityRepository;
use communities_application::ports::outbound::dtos::CommunityInsertion;
use communities_domain::Community;
use communities_domain::value_objects::{CommunityId, CommunitySlug};
use kernel::{BoxFuture, Fault};
use std::collections::HashMap;
use std::future::ready;
use std::sync::{Mutex, MutexGuard};

/// Adaptador en memoria de `CommunityRepository`.
#[derive(Default)]
pub struct InMemoryCommunityAdapter {
    communities: Mutex<HashMap<CommunityId, Community>>,
}

impl InMemoryCommunityAdapter {
    /// Un lock envenenado es una falla técnica no declarada: árbol B (ERR-3).
    fn store(&self) -> Result<MutexGuard<'_, HashMap<CommunityId, Community>>, Fault> {
        self.communities
            .lock()
            .map_err(|_| Fault::new("community store lock poisoned"))
    }
}

impl CommunityRepository for InMemoryCommunityAdapter {
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a CommunitySlug,
    ) -> BoxFuture<'a, Result<Option<Community>, Fault>> {
        let result = self
            .store()
            .map(|store| store.values().find(|c| c.slug() == slug).cloned());
        Box::pin(ready(result))
    }

    fn insert<'a>(
        &'a self,
        community: &'a Community,
    ) -> BoxFuture<'a, Result<CommunityInsertion, Fault>> {
        // Comparar y guardar bajo el mismo bloqueo: atómico, como el índice
        // único de un almacén real (PER-3). Un id repetido es el generador
        // roto, como una clave primaria violada: árbol B.
        let result = self.store().and_then(|mut store| {
            if store.contains_key(community.id()) {
                return Err(Fault::new("community id already exists"));
            }
            if store.values().any(|c| c.slug() == community.slug()) {
                return Ok(CommunityInsertion::SlugTaken);
            }
            store.insert(community.id().clone(), community.clone());
            Ok(CommunityInsertion::Inserted)
        });
        Box::pin(ready(result))
    }

    /// Actualiza la comunidad con el mismo id; con uno desconocido no crea
    /// nada: el alta es `insert`.
    fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<(), Fault>> {
        let result = self.store().map(|mut store| {
            if let Some(existing) = store.get_mut(community.id()) {
                // El slug no cambia en una actualización (contrato, PER-3).
                *existing = Community::restore(
                    community.id().clone(),
                    community.owner().clone(),
                    existing.slug().clone(),
                    community.name().clone(),
                    community.is_public(),
                );
            }
        });
        Box::pin(ready(result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use communities_application::testing::block_on;

    communities_application::community_repository_contract! {
        new_adapter: InMemoryCommunityAdapter::default(),
        run: block_on,
    }
}
