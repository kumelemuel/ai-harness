use iam_domain::Account;

/// hex_4_contracts_are_checked_in_layered_contexts: expone el dominio por el
/// nombre importado y por la ruta completa, y el dominio del kernel.
pub struct RegisterAccountResponse {
    pub account: Account,
    pub again: iam_domain::Account,
    pub identity: kernel::domain::VerifiedIdentity,
}
