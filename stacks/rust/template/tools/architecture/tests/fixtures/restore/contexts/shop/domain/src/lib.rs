pub struct Order;

impl Order {
    pub fn create() -> Self {
        Self
    }

    /// La definición y su uso dentro del dominio no cuentan.
    pub fn restore() -> Self {
        Self
    }

    pub fn copy(&self) -> Self {
        Self::restore()
    }
}
