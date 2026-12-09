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
