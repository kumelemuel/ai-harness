//! hex_3_domain_io_is_checked_in_layered_contexts: el dominio nombra una
//! primitiva de E/S del kernel (HEX-3).
use kernel::Fault;

pub struct Account;

pub fn load() -> Result<Account, Fault> {
    Ok(Account)
}

// tdd_2_testing_modules_are_checked_in_layered_contexts: un `cfg` que no es
// el de los tests.
#[cfg(feature = "debug")]
pub mod testing;
