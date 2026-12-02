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

/// tdd_2_testing_modules_are_checked_in_layered_contexts: dentro de un módulo
/// en línea sin `cfg`, también cuenta.
pub mod support {
    pub mod testing {}
}

/// Un padre con un `cfg` que no es el de los tests se compila en producción:
/// su `mod testing` cuenta.
#[cfg(feature = "debug")]
pub mod debug {
    pub mod testing {}
}

/// Dentro de un módulo con el `cfg` de los tests, el del padre ya lo cubre: no
/// se revisa.
#[cfg(test)]
mod checks {
    mod testing {}
}
