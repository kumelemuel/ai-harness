use shop_domain::Order;

/// HEX-7: un handler reconstituye para saltarse `create` y su evento.
pub fn ship() -> Order {
    Order::restore()
}

/// Los dobles (feature `testing`) sí pueden: no es producción.
#[cfg(any(test, feature = "testing"))]
pub mod testing {
    pub fn stored() -> shop_domain::Order {
        shop_domain::Order::restore()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_test_may_restore() {
        let _ = shop_domain::Order::restore();
    }
}

/// Como valor de función también reconstituye (el fixture no se compila: solo
/// lo leen los tests).
pub fn ship_all(stored: Option<()>) -> Option<Order> {
    stored.map(Order::restore)
}
