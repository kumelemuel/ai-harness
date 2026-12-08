use super::dtos::CommunityInsertion;
use communities_domain::Community;
use communities_domain::value_objects::CommunitySlug;
use kernel::{BoxFuture, Fault};

/// Puerto saliente de persistencia durable (HEX-5).
///
/// Sin errores declarados: cualquier falla es árbol B (`Fault`). "No existe"
/// no es un error: `find_*` devuelve `Option` (ERR-1).
///
/// El alta (`insert`) y la actualización (`save`) son operaciones distintas:
/// la unicidad del slug la garantiza el almacén en el alta y la devuelve como
/// respuesta (PER-3); una lectura previa no la garantiza.
pub trait CommunityRepository: Send + Sync {
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a CommunitySlug,
    ) -> BoxFuture<'a, Result<Option<Community>, Fault>>;

    /// Alta atómica: guarda la comunidad solo si ninguna otra tiene su slug.
    fn insert<'a>(
        &'a self,
        community: &'a Community,
    ) -> BoxFuture<'a, Result<CommunityInsertion, Fault>>;

    /// Actualización de la comunidad con el mismo id. El slug es inmutable:
    /// `save` conserva el guardado (cambiarlo saltaría la unicidad de `insert`).
    fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<(), Fault>>;
}
