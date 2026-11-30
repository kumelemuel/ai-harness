use crate::errors::Validation;

/// Campos que este caso de uso rechaza (ERR-2). Comparte la hoja `Validation`
/// con `CreateCommunity`, pero no su enum: aquí el nombre no llega, así que el
/// `fold` del borde no tiene un brazo para él.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckCommunitySlugAvailabilityField {
    Slug,
}

/// Contrato de error acotado (ERR-2). Un slug ocupado no es un error aquí: es
/// la respuesta (`available: false`). En `CreateCommunity`, el mismo hecho es
/// `Conflict`: lo decide cada caso de uso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckCommunitySlugAvailabilityError {
    Validation(Validation<CheckCommunitySlugAvailabilityField>),
}

impl From<Validation<CheckCommunitySlugAvailabilityField>> for CheckCommunitySlugAvailabilityError {
    fn from(leaf: Validation<CheckCommunitySlugAvailabilityField>) -> Self {
        Self::Validation(leaf)
    }
}
