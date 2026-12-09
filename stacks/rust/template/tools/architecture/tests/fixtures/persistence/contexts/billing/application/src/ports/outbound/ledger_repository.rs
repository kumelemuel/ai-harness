/// PER-3: su batería tiene el caso duplicado (`already_exists`) y el
/// concurrente solo dentro de la macro, como `#[test]`.
pub trait LedgerRepository {
    fn insert(&self);
}
