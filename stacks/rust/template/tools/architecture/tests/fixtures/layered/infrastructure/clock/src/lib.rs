//! hex_8_capability_adapters_are_checked_in_layered_contexts: el adaptador de
//! una capacidad en infraestructura compartida está en su lugar.
pub struct SystemClockAdapter;

impl kernel::Clock for SystemClockAdapter {
    fn now(&self) -> u64 {
        0
    }
}
