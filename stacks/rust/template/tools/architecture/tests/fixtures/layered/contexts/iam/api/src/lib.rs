//! hex_1_driving_adapters_are_checked_in_layered_contexts espera exactamente
//! cuatro violaciones: el dominio (por `use` y por ruta) y un puerto saliente
//! (por `use` y por el módulo `ports` importado). El puerto entrante y el
//! módulo de test no cuentan.
use iam_application::ports;
use iam_application::ports::inbound::RegisterAccountUseCase;
use iam_application::ports::outbound::PasswordHashingService;
use iam_domain::Account;

pub struct AxumRegisterAccountRoute;

pub fn register(
    _use_case: &dyn RegisterAccountUseCase,
    _hasher: &dyn PasswordHashingService,
    _again: &dyn ports::outbound::PasswordHashingService,
) -> Option<Account> {
    None::<iam_domain::Account>
}

#[cfg(test)]
mod tests {
    use iam_domain::Account;

    fn _fixture(_a: Account) {}
}

#[cfg(test)]
mod testing;
