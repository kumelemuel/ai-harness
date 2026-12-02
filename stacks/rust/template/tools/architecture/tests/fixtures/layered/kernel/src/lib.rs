pub mod shape;
pub mod trace;

pub struct Fault;

/// Dominio del kernel (`kernel::domain`): para los contratos es dominio.
pub mod domain {
    pub struct VerifiedIdentity;
}

pub trait IdGenerator {
    fn next_id(&self) -> String;
}

pub trait Clock {
    fn now(&self) -> u64;
}
