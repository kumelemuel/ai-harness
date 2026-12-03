//! Códigos estables de error para clientes (miembro de extensión `code` del
//! Problem Details). Son vocabulario de transporte: viven solo en `api`.

pub const UNAUTHENTICATED: &str = "IAM_UNAUTHENTICATED";

/// `code` del 500 genérico (`unexpected`): el mismo en todos los contextos y en
/// el de un pánico (`apps/server`), sin prefijo de contexto, porque el cliente
/// no ramifica por quién falló.
pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";
