use crate::errors::{Conflict, ContentRejected, DependencyUnavailable, Validation};

/// Campos que este caso de uso rechaza (ERR-2): solo los suyos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateCommunityField {
    Slug,
    Name,
}

/// Recursos que este caso de uso puede encontrar en conflicto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateCommunityResource {
    Community,
}

/// Contrato de error acotado (ERR-2): solo las hojas que este caso de uso
/// puede producir, con sus propios campos y recursos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateCommunityError {
    Validation(Validation<CreateCommunityField>),
    Conflict(Conflict<CreateCommunityResource>),
    ContentRejected(ContentRejected<CreateCommunityField>),
    DependencyUnavailable(DependencyUnavailable),
}

impl From<Validation<CreateCommunityField>> for CreateCommunityError {
    fn from(leaf: Validation<CreateCommunityField>) -> Self {
        Self::Validation(leaf)
    }
}

impl From<Conflict<CreateCommunityResource>> for CreateCommunityError {
    fn from(leaf: Conflict<CreateCommunityResource>) -> Self {
        Self::Conflict(leaf)
    }
}

impl From<ContentRejected<CreateCommunityField>> for CreateCommunityError {
    fn from(leaf: ContentRejected<CreateCommunityField>) -> Self {
        Self::ContentRejected(leaf)
    }
}

impl From<DependencyUnavailable> for CreateCommunityError {
    fn from(leaf: DependencyUnavailable) -> Self {
        Self::DependencyUnavailable(leaf)
    }
}
