/// Contrato de salida (HEX-4). `slug` va normalizado, como se guardaría.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckCommunitySlugAvailabilityResponse {
    pub slug: String,
    pub available: bool,
}
