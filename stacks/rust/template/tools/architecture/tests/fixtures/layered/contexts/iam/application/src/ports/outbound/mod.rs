pub mod dtos;

/// hex_6_outbound_port_types_are_checked_in_layered_contexts espera dos
/// violaciones: `HashedPassword` y el alias `Salt`, definidos junto al puerto.
/// `dtos::HashRequest` está en su lugar, e `iam_domain::Account` es del
/// dominio aunque application tenga un homónimo.
pub trait PasswordHashingService {
    fn hash(&self, plain: &str) -> String;
    fn hash_request(&self, request: dtos::HashRequest) -> HashedPassword;
    fn salt(&self) -> Salt;
    fn owner(&self) -> Option<iam_domain::Account>;
}

pub struct HashedPassword;

pub type Salt = String;
