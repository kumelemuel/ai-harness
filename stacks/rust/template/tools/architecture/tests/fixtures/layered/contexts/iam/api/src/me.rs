//! err_4_extensions_are_checked_in_layered_contexts: un extractor `Extension`
//! fuera de `Option` (o `Result`) responde 500 si falta la capa que lo inserta.
use axum::Extension;
use axum::Extension as Ext;

pub struct Account;

pub async fn me(Extension(account): Extension<Account>) -> u16 {
    let _ = account;
    200
}

pub async fn aliased(Ext(account): Ext<Account>) -> u16 {
    let _ = account;
    200
}

pub async fn full(account: axum::Extension<Account>) -> u16 {
    let _ = account;
    200
}

/// En `Option`: el handler decide qué responder si falta. No es violación.
pub async fn optional(identity: Option<Extension<Account>>) -> u16 {
    if identity.is_some() { 200 } else { 401 }
}

/// En `Result`: el rechazo llega al handler. No es violación.
pub async fn checked(
    identity: Result<Extension<Account>, axum::extract::rejection::ExtensionRejection>,
) -> u16 {
    if identity.is_ok() { 200 } else { 401 }
}

pub fn routes() {
    let _ = |Extension(account): Extension<Account>| async move { account };
}

/// Un alias de tipo de `Extension` es `Extension`.
pub type Identity = Extension<Account>;

pub async fn by_type(identity: Identity) -> u16 {
    let _ = identity;
    200
}

/// Un alias del `use` dentro de un módulo en línea.
pub mod inner {
    use axum::Extension as E;

    pub async fn nested(E(account): E<super::Account>) -> u16 {
        let _ = account;
        200
    }
}

// Código de test: no se revisa (un `mod` y un `impl` con `cfg(test)`, un
// `cfg(all(test, …))` y el archivo de un `#[cfg(test)] mod x;`).
#[cfg(test)]
mod tests {
    fn _in_tests(_account: super::Extension<super::Account>) {}
}

#[cfg(test)]
impl Account {
    fn _in_test_impl(_account: Extension<Account>) {}
}

#[cfg(all(test, feature = "slow"))]
fn _in_all_test(_account: Extension<Account>) {}

#[cfg(test)]
mod ext_tests;
