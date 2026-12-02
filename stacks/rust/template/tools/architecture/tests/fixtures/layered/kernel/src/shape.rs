//! hex_2_core_imports_are_checked_in_layered_contexts: el kernel es núcleo, y
//! su manifiesto declara `serde`.
pub fn shape(_: serde::de::IgnoredAny) {}
