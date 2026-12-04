//! Modo legacy: adoptar el harness en un proyecto con un crate por contexto
//! (las capas como módulos) y el kernel en `shared/`.
//!
//! Vive detrás de la feature `legacy` de `tools/architecture`. Cuando no queda
//! ningún contexto legacy y el kernel está en `kernel/`, se borra entero: este
//! archivo, `tests/legacy.rs`, `tests/fixtures/legacy/` y `tests/fixtures/mixed/`,
//! la feature, lo que lleva `#[cfg(feature = "legacy")]` y las ramas marcadas
//! `legacy:` (sin la feature son código muerto). Cada detector tiene su caso en
//! `tests/fixtures/layered/`, así que ninguno se queda sin un test que pruebe que
//! detecta: el CI de la plantilla corre `cargo test -p architecture
//! --no-default-features` (README del stack, «Contextos legacy»).

use super::{Crate, Layer};
use std::path::PathBuf;

/// Directorio del kernel cuando no hay `kernel/`.
pub const KERNEL_DIR: &str = "shared";

/// Módulos de capa de un crate legacy, en `src/` (directorio o archivo).
/// `infrastructure/http` es el adaptador driving: cuenta como Api, y no se lee
/// también como Infrastructure.
const MODULES: &[(&str, Layer)] = &[
    ("domain", Layer::Domain),
    ("application", Layer::Application),
    ("infrastructure", Layer::Infrastructure),
    ("infrastructure/http", Layer::Api),
];

/// Lo que distingue una capa virtual de un crate por capa.
#[derive(Debug, Clone)]
pub struct Module {
    /// Archivo del módulo de la capa (`src/domain.rs`), si existe.
    pub file: PathBuf,
    /// Submódulo que pertenece a otra capa (`infrastructure/http` es Api, no
    /// Infrastructure).
    pub skip: Option<PathBuf>,
}

impl Module {
    /// Los archivos de `sub` de la capa: sin el submódulo de otra capa (como
    /// directorio o como archivo, `http.rs`) y, en `src`, con el archivo del
    /// módulo.
    pub fn files(&self, sub: &str, files: Vec<PathBuf>) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = files
            .into_iter()
            .filter(|f| {
                !self
                    .skip
                    .as_ref()
                    .is_some_and(|s| f.starts_with(s) || *f == s.with_extension("rs"))
            })
            .collect();
        if sub == "src" && self.file.is_file() {
            files.push(self.file.clone());
            files.sort();
        }
        files
    }
}

/// Capas virtuales de un crate legacy. Todas comparten el manifiesto: lo que
/// declara está disponible en cada capa, que es justo lo que HEX-1 y HEX-2
/// tienen que ver. No tienen `tests/`: los tests del crate no pertenecen a una
/// sola capa.
pub fn layers(whole: &Crate) -> Vec<Crate> {
    MODULES
        .iter()
        .filter(|(module, _)| {
            whole.src.join(module).is_dir() || whole.src.join(format!("{module}.rs")).is_file()
        })
        .map(|(module, layer)| Crate {
            name: whole.name.clone(),
            layer: *layer,
            context: whole.context.clone(),
            dir: whole.dir.clone(),
            src: whole.src.join(module),
            tests: None,
            bridge: None,
            legacy: Some(Module {
                file: whole.src.join(format!("{module}.rs")),
                skip: MODULES
                    .iter()
                    .map(|(other, _)| *other)
                    .find(|other| other.starts_with(&format!("{module}/")))
                    .map(|other| whole.src.join(other)),
            }),
            manifest: whole.manifest.clone(),
            workspace: whole.workspace.clone(),
        })
        .collect()
}
