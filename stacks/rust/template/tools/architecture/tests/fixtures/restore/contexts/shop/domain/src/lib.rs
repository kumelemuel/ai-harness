pub struct Order;

impl Order {
    pub fn create() -> Self {
        Self
    }

    /// La definición y su uso interno no cuentan: el dominio la declara.
    pub fn restore() -> Self {
        Self::restore_unchecked()
    }

    fn restore_unchecked() -> Self {
        Self
    }
}
