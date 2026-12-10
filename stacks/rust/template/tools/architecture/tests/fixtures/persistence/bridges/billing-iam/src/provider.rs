//! PER-2: del proveedor, el puente usa solo el contrato del caso de uso.

/// El caso de uso, por su puerto entrante: bien.
use iam_application::ports::inbound::GetAccountProfileUseCase;
/// Un puerto saliente del proveedor: se saltaría su caso de uso.
use iam_application::ports::outbound::AccountRepository;

pub fn wire(_use_case: &dyn GetAccountProfileUseCase, _accounts: &dyn AccountRepository) {
    // El handler concreto del proveedor, por ruta completa: tampoco.
    let _ = iam_application::queries::get_account_profile::GetAccountProfileHandler::new;
}

#[cfg(test)]
mod tests {
    // En un test, el doble del proveedor sí.
    use iam_application::testing::StubGetAccountProfileUseCase;
}

/// Un prefijo importado y un glob tampoco esconden lo que se nombra.
use iam_application::ports;
use iam_application::workflows::*;
/// Un doble del proveedor fuera de un test es producción.
use iam_application::testing::FakeAccountAdapter;
/// El contrato de un caso de uso por su módulo: bien.
use iam_application::queries::get_account_profile::GetAccountProfileQuery;

pub fn more(_sessions: &dyn ports::outbound::SessionRepository, _query: GetAccountProfileQuery) {
    let _ = OnboardAccountWorkflow::new;
    let _ = FakeAccountAdapter::empty;
}
