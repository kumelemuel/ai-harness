/// El kernel tampoco.
pub fn leak() {
    let _ = shop_domain::Order::restore();
}
