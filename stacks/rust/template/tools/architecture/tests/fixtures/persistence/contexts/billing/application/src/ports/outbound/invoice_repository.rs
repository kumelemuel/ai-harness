/// PER-3: un puerto con `insert` necesita en su batería un caso de alta
/// duplicada y uno de altas concurrentes; esta solo tiene el primero.
pub trait InvoiceRepository {
    fn insert(&self);
}
