//! hex_3_domain_io_is_checked_in_layered_contexts: el dominio nombra una
//! primitiva de E/S del kernel (HEX-3).
use kernel::Fault;

pub struct Account;

pub fn load() -> Result<Account, Fault> {
    Ok(Account)
}
