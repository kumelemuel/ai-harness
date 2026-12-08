//! Dobles de los puertos salientes y baterías de contrato (TDD-2): código de
//! primera clase.
//!
//! Los dobles se nombran como adaptadores (HEX-5) con un prefijo de la lista
//! cerrada de TDD-2: `Fake` si tienen estado, `Fixed` o `Stub` si responden
//! fijo, `Spy` si registran llamadas. Cada doble pasa la misma batería de
//! contrato (`contracts`) que los adaptadores reales. Disponibles para los
//! tests de este crate y, con la feature `testing`, para los de otras capas.

use crate::ports::outbound::dtos::{
    CommunityInsertion, ModerationError, ModerationVerdict, ReviewContentRequest,
};
use crate::ports::outbound::{
    CommunityEventPublisher, CommunityHistoryRepository, CommunityRepository, ModerationGateway,
};
use communities_domain::value_objects::{CommunityId, CommunitySlug};
use communities_domain::{Community, CommunityEvent};
use contracts::moderation_gateway::Scenario;
use kernel::{BoxFuture, Failure, Fault, IdGenerator};
use std::future::{Future, ready};
use std::pin::pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};

pub mod contracts;

/// Ejecuta un future sin runtime externo.
///
/// Pensado para fakes que resuelven de inmediato; no sirve para IO real.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        std::thread::yield_now();
    }
}

/// Operación de `CommunityRepository`, para hacer fallar solo esa en un
/// `FakeCommunityAdapter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommunityOperation {
    FindBySlug,
    Insert,
    Save,
}

/// Doble de `CommunityRepository`: guarda en memoria, o falla.
///
/// `failing()` hace fallar todas las operaciones. Para que un handler llegue a
/// una llamada posterior a la primera y falle esa, `failing_on(op)`: las demás
/// siguen el contrato (buscan lo guardado, `insert` da de alta).
pub struct FakeCommunityAdapter {
    communities: Mutex<Vec<Community>>,
    /// `failing()`: todas, también las que se agreguen al puerto.
    failing_all: bool,
    failing: Vec<CommunityOperation>,
    /// `stale_reads()`: `find_by_slug` no ve lo guardado.
    stale_reads: bool,
}

impl FakeCommunityAdapter {
    pub fn empty() -> Self {
        Self {
            communities: Mutex::new(Vec::new()),
            failing_all: false,
            failing: Vec::new(),
            stale_reads: false,
        }
    }

    /// Simula una falla técnica no declarada (árbol B) en todas las
    /// operaciones.
    pub fn failing() -> Self {
        Self {
            failing_all: true,
            ..Self::empty()
        }
    }

    /// Además, `operation` responde un `Fault` (árbol B).
    pub fn failing_on(mut self, operation: CommunityOperation) -> Self {
        self.failing.push(operation);
        self
    }

    /// `find_by_slug` responde `None` aunque el slug esté guardado: simula
    /// otra alta que gana el slug entre la lectura y la escritura (PER-3).
    /// `insert` sigue el contrato.
    pub fn stale_reads(mut self) -> Self {
        self.stale_reads = true;
        self
    }

    pub fn saved(&self) -> Vec<Community> {
        self.communities
            .lock()
            .expect("invariante: fake sin envenenar")
            .clone()
    }

    fn outage(&self, operation: CommunityOperation) -> Result<(), Fault> {
        if self.failing_all || self.failing.contains(&operation) {
            return Err(Fault::new("fake repository outage"));
        }
        Ok(())
    }
}

impl CommunityRepository for FakeCommunityAdapter {
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a CommunitySlug,
    ) -> BoxFuture<'a, Result<Option<Community>, Fault>> {
        let result = self.outage(CommunityOperation::FindBySlug).map(|()| {
            let found = self.saved().into_iter().find(|c| c.slug() == slug);
            found.filter(|_| !self.stale_reads)
        });
        Box::pin(ready(result))
    }

    fn insert<'a>(
        &'a self,
        community: &'a Community,
    ) -> BoxFuture<'a, Result<CommunityInsertion, Fault>> {
        let result = self.outage(CommunityOperation::Insert).and_then(|()| {
            // Comparar y guardar bajo el mismo bloqueo: atómico (PER-3).
            let mut communities = self
                .communities
                .lock()
                .expect("invariante: fake sin envenenar");
            if communities.iter().any(|c| c.id() == community.id()) {
                return Err(Fault::new("fake repository: id repetido"));
            }
            if communities.iter().any(|c| c.slug() == community.slug()) {
                return Ok(CommunityInsertion::SlugTaken);
            }
            communities.push(community.clone());
            Ok(CommunityInsertion::Inserted)
        });
        Box::pin(ready(result))
    }

    /// Actualiza la comunidad con el mismo id; con uno desconocido no crea
    /// nada (contrato).
    fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<(), Fault>> {
        let result = self.outage(CommunityOperation::Save).map(|()| {
            let mut communities = self
                .communities
                .lock()
                .expect("invariante: fake sin envenenar");
            if let Some(existing) = communities.iter_mut().find(|c| c.id() == community.id()) {
                // El slug no cambia en una actualización (contrato).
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

/// Doble de `ModerationGateway`: responde según el escenario y registra lo que
/// se le pidió revisar. `failing()` responde un `Fault` (árbol B), que no es un
/// escenario del contrato: el contrato fija lo que el servicio responde.
pub struct FakeModerationAdapter {
    scenario: Scenario,
    failing: bool,
    reviewed: Mutex<Vec<String>>,
}

impl FakeModerationAdapter {
    pub fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            failing: false,
            reviewed: Mutex::new(Vec::new()),
        }
    }

    /// Simula una falla técnica no declarada (árbol B).
    pub fn failing() -> Self {
        Self {
            failing: true,
            ..Self::approving()
        }
    }

    pub fn approving() -> Self {
        Self::new(Scenario::Approves)
    }

    pub fn rejecting() -> Self {
        Self::new(Scenario::Rejects)
    }

    pub fn unavailable() -> Self {
        Self::new(Scenario::Unavailable)
    }

    /// Contenidos que se le pidió revisar, en orden.
    pub fn reviewed(&self) -> Vec<String> {
        self.reviewed
            .lock()
            .expect("invariante: fake sin envenenar")
            .clone()
    }
}

impl ModerationGateway for FakeModerationAdapter {
    fn review_content(
        &self,
        request: ReviewContentRequest,
    ) -> BoxFuture<'_, Result<ModerationVerdict, Failure<ModerationError>>> {
        self.reviewed
            .lock()
            .expect("invariante: fake sin envenenar")
            .push(request.content);
        let result = match self.scenario {
            _ if self.failing => Err(Failure::Unexpected(Fault::new("fake moderation outage"))),
            Scenario::Approves => Ok(ModerationVerdict::Approved),
            Scenario::Rejects => Ok(ModerationVerdict::Rejected {
                reason: "fake moderation rejected the content".into(),
            }),
            Scenario::Unavailable => Err(Failure::expected(ModerationError::Unavailable)),
        };
        Box::pin(ready(result))
    }
}

/// Doble de `CommunityHistoryRepository`: guarda en memoria, o falla siempre.
pub struct FakeCommunityHistoryAdapter {
    events: Mutex<Vec<CommunityEvent>>,
    failing: bool,
}

impl FakeCommunityHistoryAdapter {
    pub fn empty() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
            failing: false,
        }
    }

    /// Simula una falla técnica no declarada (árbol B).
    pub fn failing() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
            failing: true,
        }
    }
}

impl CommunityHistoryRepository for FakeCommunityHistoryAdapter {
    fn append<'a>(&'a self, event: &'a CommunityEvent) -> BoxFuture<'a, Result<(), Fault>> {
        let result = if self.failing {
            Err(Fault::new("fake history outage"))
        } else {
            self.events
                .lock()
                .expect("invariante: fake sin envenenar")
                .push(event.clone());
            Ok(())
        };
        Box::pin(ready(result))
    }

    fn history_of<'a>(
        &'a self,
        community_id: &'a CommunityId,
    ) -> BoxFuture<'a, Result<Vec<CommunityEvent>, Fault>> {
        let result = if self.failing {
            Err(Fault::new("fake history outage"))
        } else {
            Ok(self
                .events
                .lock()
                .expect("invariante: fake sin envenenar")
                .iter()
                .filter(|event| event.community_id() == community_id)
                .cloned()
                .collect())
        };
        Box::pin(ready(result))
    }
}

/// Doble de `CommunityEventPublisher`: registra lo que se publicó, en orden.
#[derive(Default)]
pub struct SpyCommunityEventAdapter {
    published: Mutex<Vec<CommunityEvent>>,
    failing: bool,
}

impl SpyCommunityEventAdapter {
    /// Registra lo que recibe y responde un `Fault` (árbol B).
    pub fn failing() -> Self {
        Self {
            failing: true,
            ..Self::default()
        }
    }

    pub fn published(&self) -> Vec<CommunityEvent> {
        self.published
            .lock()
            .expect("invariante: spy sin envenenar")
            .clone()
    }
}

impl CommunityEventPublisher for SpyCommunityEventAdapter {
    fn publish<'a>(&'a self, events: &'a [CommunityEvent]) -> BoxFuture<'a, Result<(), Fault>> {
        self.published
            .lock()
            .expect("invariante: spy sin envenenar")
            .extend_from_slice(events);
        let result = if self.failing {
            Err(Fault::new("fake publisher outage"))
        } else {
            Ok(())
        };
        Box::pin(ready(result))
    }
}

pub struct FixedIdGeneratorAdapter(pub &'static str);

impl IdGenerator for FixedIdGeneratorAdapter {
    fn next_id(&self) -> String {
        self.0.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::community_repository_contract! {
        new_adapter: FakeCommunityAdapter::empty(),
        run: block_on,
    }

    crate::community_history_repository_contract! {
        new_adapter: FakeCommunityHistoryAdapter::empty(),
        run: block_on,
    }

    crate::community_event_publisher_contract! {
        new_adapter: SpyCommunityEventAdapter::default(),
        run: block_on,
    }

    crate::moderation_gateway_contract! {
        new_adapter: FakeModerationAdapter::new,
        run: block_on,
        approves: supported,
        rejects: supported,
        unavailable: supported,
    }
}
