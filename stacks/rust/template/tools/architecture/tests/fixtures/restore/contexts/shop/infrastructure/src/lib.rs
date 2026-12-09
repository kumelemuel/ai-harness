/// El adaptador de persistencia reconstituye: es su trabajo.
pub fn load() -> shop_domain::Order {
    shop_domain::Order::restore()
}
