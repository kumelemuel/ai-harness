//! Payloads de `CommunityRepository`.

/// Respuesta del almacén a un alta (PER-3). Que el slug ya exista es éxito del
/// puerto: el almacén respondió sobre su estado, como un `ModerationVerdict`
/// de rechazo (ERR-3). Qué hacer con eso lo decide el caso de uso (ERR-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommunityInsertion {
    Inserted,
    /// Otra comunidad ya tiene el slug: no se guardó nada.
    SlugTaken,
}
