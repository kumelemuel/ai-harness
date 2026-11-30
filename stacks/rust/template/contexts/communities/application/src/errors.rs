//! Hojas de error compartidas del contexto (ERR-2).
//!
//! Viven en `application` porque `api` solo ve `application` (HEX-4). Cada
//! contrato `{Verb}{Noun}Error` declara qué hojas admite con una variante por hoja.
//!
//! Lo que una hoja nombra (el campo, el recurso) es un enum cerrado **del caso
//! de uso** (`{Verb}{Noun}Field`, `{Verb}{Noun}Resource`), junto a su `error.rs`:
//! solo las variantes que ese caso de uso emite. Así el `fold` del borde nombra
//! cada una sin comodín (ERR-4) y no tiene brazos para campos que su caso de
//! uso no produce. Si un campo se rechaza por varios motivos, cada uno con su
//! código, la variante lleva el motivo (`Owner(OwnerRejection)`, con
//! `enum OwnerRejection { Nil, WrongFormat }`).

/// Un campo de la petición que el dominio rechazó. `F` es el enum de campos del
/// caso de uso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Validation<F> {
    pub field: F,
}

/// El recurso ya existe. `R` es el enum de recursos del caso de uso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conflict<R> {
    pub resource: R,
}

/// El recurso no existe. "No existe" en un puerto es `None` (ERR-1): el caso de
/// uso decide que es un error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotFound<R> {
    pub resource: R,
}

/// Un colaborador revisó el contenido y lo rechazó (p. ej. la moderación).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentRejected<F> {
    pub field: F,
    pub reason: String,
}

/// Un colaborador declaró que no pudo completar (ERR-3): no disponible, timeout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyUnavailable {
    pub dependency: &'static str,
}
