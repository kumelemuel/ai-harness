//! hex_8_capability_adapters_are_checked_in_layered_contexts: una capacidad
//! del kernel implementada dentro de un contexto, con alias.
use kernel::IdGenerator as Ids;

pub struct UuidIdGeneratorAdapter;

impl Ids for UuidIdGeneratorAdapter {
    fn next_id(&self) -> String {
        String::new()
    }
}
