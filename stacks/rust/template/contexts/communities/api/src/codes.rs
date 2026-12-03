//! Códigos estables de error para clientes (miembro de extensión `code` del
//! Problem Details). Son vocabulario de transporte: viven solo en `api`.

pub const INVALID_COMMUNITY_SLUG: &str = "COMMUNITIES_INVALID_COMMUNITY_SLUG";
pub const INVALID_COMMUNITY_NAME: &str = "COMMUNITIES_INVALID_COMMUNITY_NAME";
pub const SLUG_ALREADY_EXISTS: &str = "COMMUNITIES_SLUG_ALREADY_EXISTS";
pub const CONTENT_REJECTED: &str = "COMMUNITIES_CONTENT_REJECTED";
pub const DEPENDENCY_UNAVAILABLE: &str = "COMMUNITIES_DEPENDENCY_UNAVAILABLE";

/// `code` del 500 genérico (`unexpected`): el mismo en todos los contextos y en
/// el de un pánico (`apps/server`), sin prefijo de contexto, porque el cliente
/// no ramifica por quién falló.
pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";
