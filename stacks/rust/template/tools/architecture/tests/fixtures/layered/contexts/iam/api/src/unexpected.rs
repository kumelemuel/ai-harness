//! err_4_driving_output_is_checked_in_layered_contexts: la capa api escribe en
//! la salida en lugar de usar el `FaultReporter` (ERR-4). Una sola violación:
//! la del `#[cfg(test)]` no cuenta.

pub fn unexpected(detail: &str) {
    eprintln!("iam: unexpected fault: {detail}");
}

#[cfg(test)]
mod tests {
    fn _trace() {
        eprintln!("solo en tests");
    }
}
