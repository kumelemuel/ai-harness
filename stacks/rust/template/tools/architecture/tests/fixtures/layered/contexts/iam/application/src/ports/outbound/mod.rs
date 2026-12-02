pub mod dtos;

use crate::domain::AccountNote;

/// hex_6_outbound_port_types_are_checked_in_layered_contexts espera cuatro
/// violaciones: `HashedPassword` y el alias `Salt`, definidos junto al puerto,
/// y `AccountDraft` (ruta completa) y `AccountNote` (importado), de un módulo
/// `domain` de application.
/// `dtos::HashRequest` está en su lugar, e `iam_domain::Account` es del
/// dominio aunque application tenga un homónimo.
pub trait PasswordHashingService {
    fn hash(&self, plain: &str) -> String;
    fn hash_request(&self, request: dtos::HashRequest) -> HashedPassword;
    fn salt(&self) -> Salt;
    fn owner(&self) -> Option<iam_domain::Account>;
    fn draft(&self) -> crate::domain::AccountDraft;
    fn note(&self) -> AccountNote;
}

pub struct HashedPassword;

pub type Salt = String;
