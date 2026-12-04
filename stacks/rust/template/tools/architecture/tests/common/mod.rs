#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// legacy: el modo legacy entero (feature `legacy` de `tools/architecture`).
#[cfg(feature = "legacy")]
pub mod legacy;

/// Marcadores de modelo del kernel (HEX-8): abiertos, sin vocabulario de un contexto.
/// La misma lista está en HEX-8 (`core/principles/hexagonal.md`). Es la lista de
/// los admitidos, no la de los definidos: `kernel/src/model.rs` trae solo los que
/// usa la plantilla, y un proyecto agrega `Entity` o `Identifier` si los usa. Sin marcadores de
/// error: HEX-8 los admite solo si el lenguaje los necesita, y en Rust el `enum`
/// del contrato ya cierra la jerarquía.
pub const MODEL_MARKERS: &[&str] = &[
    "ValueObject",
    "Entity",
    "AggregateRoot",
    "Identifier",
    "DomainEvent",
];

/// Capacidades técnicas transversales del kernel: lista cerrada de HEX-8.
/// Agregar una exige cambiar HEX-8 (`core/principles/hexagonal.md`) y este test
/// en el mismo commit.
pub const CAPABILITIES: &[&str] = &["Clock", "IdGenerator", "FaultReporter"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Kernel,
    Domain,
    Application,
    Infrastructure,
    /// Adaptadores driving: `contexts/{ctx}/api` (por contexto) o `apps/api` (central).
    Api,
    /// Borde compartido por los adaptadores driving: `edge/*`.
    Edge,
    Bootstrap,
    /// Capa anticorrupción entre dos contextos (PER-2):
    /// `bridges/{consumidor}-{proveedor}`. Ve el application de los dos.
    Bridge,
}

#[derive(Debug)]
pub struct Crate {
    pub name: String,
    pub layer: Layer,
    pub context: Option<String>,
    /// Directorio del `Cargo.toml`.
    pub dir: PathBuf,
    /// Raíz del código de la capa: `dir/src` en un crate por capa; el módulo de
    /// la capa en un contexto legacy (`contexts/iam/src/domain`).
    pub src: PathBuf,
    /// Tests de integración de la capa: `dir/tests`. En un contexto legacy no
    /// hay: los `tests/` del crate no pertenecen a una sola capa.
    pub tests: Option<PathBuf>,
    /// legacy: `Some` si es una capa virtual de un contexto legacy.
    #[cfg(feature = "legacy")]
    pub legacy: Option<legacy::Module>,
    pub manifest: toml::Table,
    /// `Bridge`: `(consumidor, proveedor)`, del nombre de su directorio.
    pub bridge: Option<(String, String)>,
    /// `[workspace.dependencies]` de la raíz, para resolver `dep.workspace = true`.
    pub workspace: toml::Table,
}

impl Crate {
    /// Ruta escrita como en un crate por capa (`src/ports/inbound`, `tests`),
    /// resuelta contra la raíz real de la capa. `None` si la capa no tiene ese
    /// directorio (los `tests/` de un contexto legacy).
    pub fn path(&self, sub: &str) -> Option<PathBuf> {
        let (head, rest) = sub.split_once('/').unwrap_or((sub, ""));
        let base = match head {
            "src" => self.src.clone(),
            "tests" => self.tests.clone()?,
            _ => return Some(self.dir.join(sub)),
        };
        Some(if rest.is_empty() {
            base
        } else {
            base.join(rest)
        })
    }

    /// Archivos `.rs` bajo [`Crate::path`]; vacío si la capa no lo tiene. En
    /// legacy, `files("src")` incluye el archivo del módulo y excluye el
    /// submódulo de otra capa.
    pub fn files(&self, sub: &str) -> Vec<PathBuf> {
        let files = self.path(sub).map(|p| rust_files(&p)).unwrap_or_default();
        #[cfg(feature = "legacy")]
        let files = match &self.legacy {
            Some(module) => module.files(sub, files),
            None => files,
        };
        files
    }

    /// `true` si es una capa virtual de un contexto legacy. Sin la feature
    /// `legacy`, nunca: las ramas que lo preguntan son código muerto, y se
    /// borran con el modo legacy.
    pub fn is_legacy(&self) -> bool {
        #[cfg(feature = "legacy")]
        return self.legacy.is_some();
        #[cfg(not(feature = "legacy"))]
        false
    }

    /// Nombres de paquete de todas las dependencias declaradas (ver [`dependency_names`]).
    pub fn dependencies(&self) -> Vec<String> {
        dependency_names(&self.manifest, &self.workspace)
    }

    /// `(sección, paquete)` de cada dependencia, en el orden de [`Crate::dependencies`].
    pub fn sectioned_dependencies(&self) -> Vec<(String, String)> {
        declared_dependencies(&self.manifest)
            .into_iter()
            .map(|(section, _, _)| section)
            .zip(self.dependencies())
            .collect()
    }
}

/// Secciones de dependencias de un manifiesto.
pub const DEPENDENCY_SECTIONS: &[&str] =
    &["dependencies", "dev-dependencies", "build-dependencies"];

/// Cada dependencia declarada en `manifest`, también las de
/// `[target.'cfg(…)'.*]`: `(sección, clave, valor)`.
pub fn declared_dependencies(manifest: &toml::Table) -> Vec<(String, String, toml::Value)> {
    let mut tables: Vec<(String, &toml::Table)> = DEPENDENCY_SECTIONS
        .iter()
        .filter_map(|section| Some((section.to_string(), manifest.get(*section)?.as_table()?)))
        .collect();
    if let Some(targets) = manifest.get("target").and_then(|t| t.as_table()) {
        for (cfg, target) in targets {
            for section in DEPENDENCY_SECTIONS {
                if let Some(table) = target.get(*section).and_then(|v| v.as_table()) {
                    tables.push((format!("target.'{cfg}'.{section}"), table));
                }
            }
        }
    }
    tables
        .into_iter()
        .flat_map(|(section, table)| {
            table
                .iter()
                .map(move |(k, v)| (section.clone(), k.clone(), v.clone()))
        })
        .collect()
}

fn inherits(value: &toml::Value) -> bool {
    value.get("workspace").and_then(toml::Value::as_bool) == Some(true)
}

fn package_of(value: &toml::Value) -> Option<String> {
    value.get("package")?.as_str().map(str::to_string)
}

/// Nombres de paquete de las dependencias de `manifest`. Resuelve los
/// renombres (`foo = { package = "axum" }`), también cuando el renombre está en
/// `[workspace.dependencies]` y el miembro solo dice `foo.workspace = true`.
pub fn dependency_names(manifest: &toml::Table, workspace: &toml::Table) -> Vec<String> {
    declared_dependencies(manifest)
        .into_iter()
        .map(|(_, key, value)| {
            let inherited = inherits(&value)
                .then(|| workspace.get(&key).and_then(package_of))
                .flatten();
            package_of(&value).or(inherited).unwrap_or(key)
        })
        .collect()
}

/// Dependencias que no heredan del workspace (`workspace = true`): `(sección, clave)`.
pub fn non_inherited(manifest: &toml::Table) -> Vec<(String, String)> {
    declared_dependencies(manifest)
        .into_iter()
        .filter(|(_, _, value)| !inherits(value))
        .map(|(section, key, _)| (section, key))
        .collect()
}

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("invariante: la raíz del workspace existe")
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.join("Cargo.toml").exists() || p.is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// `[workspace.dependencies]` del `Cargo.toml` de `root`.
pub fn workspace_dependencies_at(root: &Path) -> toml::Table {
    let text =
        fs::read_to_string(root.join("Cargo.toml")).expect("invariante: Cargo.toml raíz legible");
    let manifest: toml::Table = text.parse().expect("invariante: Cargo.toml raíz válido");
    manifest
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(|d| d.as_table())
        .cloned()
        .unwrap_or_default()
}

fn load(dir: PathBuf, layer: Layer, context: Option<String>, workspace: &toml::Table) -> Crate {
    let text = fs::read_to_string(dir.join("Cargo.toml")).expect("invariante: Cargo.toml legible");
    let manifest: toml::Table = text.parse().expect("invariante: Cargo.toml válido");
    let name = manifest["package"]["name"]
        .as_str()
        .expect("invariante: package.name")
        .to_string();
    Crate {
        name,
        layer,
        context,
        src: dir.join("src"),
        tests: Some(dir.join("tests")),
        #[cfg(feature = "legacy")]
        legacy: None,
        dir,
        manifest,
        bridge: None,
        workspace: workspace.clone(),
    }
}

/// Clasifica cada crate del workspace por su ubicación.
///
/// - `kernel/` → Kernel
/// - `edge/*` → Edge
/// - `infrastructure/*` → Infrastructure compartida, sin contexto: adaptadores de
///   las capacidades del kernel (HEX-8). Por HEX-1 solo ve el kernel.
/// - `contexts/{ctx}/{domain|application|infrastructure|api}/` → capa del contexto
/// - `contexts/{ctx}/infrastructure-{tecnología}/` → Infrastructure del contexto,
///   con los drivers de esa tecnología (PER-4)
/// - `bridges/{consumidor}-{proveedor}/` → Bridge: capa anticorrupción (PER-2)
/// - `apps/api/` → Api central · otros `apps/*` y `app/` → Bootstrap
///
/// Legacy (feature `legacy`, ver [`legacy`]): sin `kernel/`, el kernel es
/// `shared/`, y un contexto con `Cargo.toml` propio (`contexts/{ctx}/Cargo.toml`)
/// se clasifica por sus módulos de capa. `tools/` no se clasifica.
pub fn crates() -> Vec<Crate> {
    crates_at(&root())
}

/// Lecturas de un nombre de puente como `{consumidor}-{proveedor}`, con dos
/// contextos distintos que existen: `billing-iam` → `[("billing", "iam")]`.
pub fn bridge_pairs(name: &str, contexts: &[String]) -> Vec<(String, String)> {
    contexts
        .iter()
        .filter_map(|consumer| {
            let provider = name.strip_prefix(consumer.as_str())?.strip_prefix('-')?;
            (provider != consumer && contexts.iter().any(|c| c == provider))
                .then(|| (consumer.clone(), provider.to_string()))
        })
        .collect()
}

/// [`crates`] sobre un workspace cualquiera (los tests lo usan con fixtures).
pub fn crates_at(root: &Path) -> Vec<Crate> {
    let ws = workspace_dependencies_at(root);
    let load = |dir: PathBuf, layer: Layer, context: Option<String>| load(dir, layer, context, &ws);
    let kernel = root.join("kernel");
    // legacy: sin `kernel/`, el kernel es `legacy::KERNEL_DIR`.
    #[cfg(feature = "legacy")]
    let kernel = if kernel.join("Cargo.toml").exists() {
        kernel
    } else {
        root.join(legacy::KERNEL_DIR)
    };
    assert!(
        kernel.join("Cargo.toml").exists(),
        "no hay {}: tools/architecture espera el kernel en `kernel/` (README del stack, \
         «Contextos legacy»)",
        kernel.join("Cargo.toml").display()
    );
    let mut crates = vec![load(kernel, Layer::Kernel, None)];

    for edge_dir in subdirs(&root.join("edge")) {
        if edge_dir.join("Cargo.toml").exists() {
            crates.push(load(edge_dir, Layer::Edge, None));
        }
    }

    for shared_dir in subdirs(&root.join("infrastructure")) {
        if shared_dir.join("Cargo.toml").exists() {
            crates.push(load(shared_dir, Layer::Infrastructure, None));
        }
    }

    for context_dir in subdirs(&root.join("contexts")) {
        let context = context_dir
            .file_name()
            .expect("invariante: directorio con nombre")
            .to_string_lossy()
            .to_string();
        // legacy: un crate por contexto, clasificado por sus módulos.
        if context_dir.join("Cargo.toml").exists() {
            #[cfg(feature = "legacy")]
            {
                let whole = load(context_dir.clone(), Layer::Bootstrap, Some(context));
                crates.extend(legacy::layers(&whole));
                continue;
            }
            #[cfg(not(feature = "legacy"))]
            panic!(
                "contexts/{context} tiene un Cargo.toml propio (un crate por contexto): \
                 tools/architecture espera un crate por capa en contexts/{context}/{{capa}} \
                 (README del stack, «Contextos legacy»)"
            );
        }
        for layer_dir in subdirs(&context_dir) {
            if !layer_dir.join("Cargo.toml").exists() {
                continue;
            }
            let layer = match layer_dir.file_name().and_then(|n| n.to_str()) {
                Some("domain") => Layer::Domain,
                Some("application") => Layer::Application,
                Some("infrastructure") => Layer::Infrastructure,
                Some(name) if name.starts_with("infrastructure-") => Layer::Infrastructure,
                Some("api") => Layer::Api,
                other => panic!("capa desconocida en contexts/{context}: {other:?}"),
            };
            crates.push(load(layer_dir, layer, Some(context.clone())));
        }
    }

    let contexts: Vec<String> = subdirs(&root.join("contexts"))
        .iter()
        .filter_map(|d| d.file_name().map(|n| n.to_string_lossy().to_string()))
        .collect();
    for bridge_dir in subdirs(&root.join("bridges")) {
        if !bridge_dir.join("Cargo.toml").exists() {
            continue;
        }
        let name = bridge_dir
            .file_name()
            .expect("invariante: directorio con nombre")
            .to_string_lossy()
            .to_string();
        let mut pairs = bridge_pairs(&name, &contexts);
        let pair = match pairs.len() {
            1 => pairs.remove(0),
            0 => panic!(
                "bridges/{name} no nombra dos contextos de contexts/: un puente se llama \
                 {{consumidor}}-{{proveedor}} (README del stack, «Disposición (RS-1)»)"
            ),
            _ => panic!(
                "bridges/{name} admite más de una lectura como {{consumidor}}-{{proveedor}} \
                 ({pairs:?}): renombra el puente o un contexto"
            ),
        };
        let mut krate = load(bridge_dir, Layer::Bridge, None);
        krate.bridge = Some(pair);
        crates.push(krate);
    }

    for app_dir in subdirs(&root.join("apps")) {
        if !app_dir.join("Cargo.toml").exists() {
            continue;
        }
        let layer = if app_dir.ends_with("api") {
            Layer::Api
        } else {
            Layer::Bootstrap
        };
        crates.push(load(app_dir, layer, None));
    }

    if root.join("app/Cargo.toml").exists() {
        crates.push(load(root.join("app"), Layer::Bootstrap, None));
    }

    crates
}

/// Directorios de los miembros que declara `[workspace]` en `root`: expande
/// los globs de `members` (solo `*` por segmento) y quita `exclude`. Incluye la
/// raíz si además es un paquete.
pub fn expand_members(root: &Path, workspace_manifest: &toml::Table) -> Vec<PathBuf> {
    fn strings(table: Option<&toml::Value>) -> Vec<String> {
        table
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }
    let workspace = workspace_manifest.get("workspace");
    let exclude: Vec<PathBuf> = strings(workspace.and_then(|w| w.get("exclude")))
        .iter()
        .map(|e| root.join(e))
        .collect();
    let mut found: Vec<PathBuf> = Vec::new();
    for pattern in strings(workspace.and_then(|w| w.get("members"))) {
        let mut dirs = vec![root.to_path_buf()];
        for segment in pattern.split('/') {
            dirs = dirs
                .into_iter()
                .flat_map(|dir| {
                    if segment == "*" {
                        subdirs(&dir).into_iter().filter(|d| d.is_dir()).collect()
                    } else {
                        vec![dir.join(segment)]
                    }
                })
                .collect();
        }
        found.extend(
            dirs.into_iter()
                .filter(|d| d.join("Cargo.toml").exists() && !exclude.contains(d)),
        );
    }
    if workspace_manifest.contains_key("package") {
        found.push(root.to_path_buf());
    }
    found.sort();
    found.dedup();
    found
}

/// Cada miembro del workspace con su manifiesto, según `[workspace] members`:
/// también los contextos legacy y los crates que [`crates`] no clasifica.
pub fn workspace_members() -> Vec<(PathBuf, toml::Table)> {
    workspace_members_at(&root())
}

/// [`workspace_members`] sobre un workspace cualquiera (los tests lo usan con fixtures).
pub fn workspace_members_at(root: &Path) -> Vec<(PathBuf, toml::Table)> {
    let text =
        fs::read_to_string(root.join("Cargo.toml")).expect("invariante: Cargo.toml raíz legible");
    let manifest: toml::Table = text.parse().expect("invariante: Cargo.toml raíz válido");
    expand_members(root, &manifest)
        .into_iter()
        .map(|dir| {
            let text =
                fs::read_to_string(dir.join("Cargo.toml")).expect("invariante: Cargo.toml legible");
            let member = text.parse().expect("invariante: Cargo.toml válido");
            (dir, member)
        })
        .collect()
}

pub fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return files;
    };
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

pub fn parse(path: &Path) -> syn::File {
    let text = fs::read_to_string(path).expect("invariante: archivo legible");
    syn::parse_file(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn relative(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap_or(path)
        .display()
        .to_string()
}

/// Variable de entorno que convierte un conjunto vacío en un fallo.
///
/// Un test que no encuentra nada sobre qué actuar es indistinguible de uno que
/// verificó todo. En un proyecto recién creado puede ser legítimo que aún no
/// haya, por ejemplo, `queries/`, así que sin la variable un conjunto vacío
/// pasa. El CI del harness la activa sobre la plantilla, que debe ejercitar
/// cada regla.
pub const REQUIRE_MATERIAL: &str = "ARCH_REQUIRE_MATERIAL";

fn material_required() -> bool {
    std::env::var(REQUIRE_MATERIAL).is_ok_and(|v| v == "1")
}

/// Exenciones de material: `tools/architecture/material-exempt.txt`.
pub const MATERIAL_EXEMPT: &str = "material-exempt.txt";

/// Exenciones de un test: conjunto → motivo.
#[derive(Debug, Default)]
pub struct Exemptions {
    id: String,
    sets: BTreeMap<String, String>,
}

impl IntoIterator for Exemptions {
    type Item = (String, String);
    type IntoIter = std::collections::btree_map::IntoIter<String, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.sets.into_iter()
    }
}

/// Campos de una línea de exenciones: `<test> | <conjunto> | <motivo>`.
fn exemption_fields(line: &str) -> Option<Vec<&str>> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    Some(line.split('|').map(str::trim).collect())
}

/// Exenciones de `id` en el texto de `material-exempt.txt`. Las líneas mal
/// formadas las reporta `exemption_problems`, no esta función.
pub fn parse_exemptions(text: &str, id: &str) -> Exemptions {
    let sets = text
        .lines()
        .filter_map(exemption_fields)
        .filter(|f| f.len() == 3 && f[0] == id && !f[1].is_empty() && !f[2].is_empty())
        .map(|f| (f[1].to_string(), f[2].to_string()))
        .collect();
    Exemptions {
        id: id.to_string(),
        sets,
    }
}

/// Informe de material de un test; vacío si está bien.
///
/// - Un conjunto vacío falla con `required` (`ARCH_REQUIRE_MATERIAL=1`),
///   salvo que esté exento.
/// - Una exención de un conjunto con elementos pide borrarla, y una de un
///   conjunto que el test no recorre es un error. Las dos fallan siempre: la
///   exención solo se achica, como la línea base.
pub fn material_report(material: &[(&str, usize)], exempt: &Exemptions, required: bool) -> String {
    let mut lines = Vec::new();
    let missing: Vec<&str> = material
        .iter()
        .filter(|(what, count)| *count == 0 && !exempt.sets.contains_key(*what))
        .map(|(what, _)| *what)
        .collect();
    if required && !missing.is_empty() {
        lines.push(format!(
            "  - sin material ({REQUIRE_MATERIAL}=1): la regla no encontró sobre qué actuar"
        ));
        lines.extend(missing.iter().map(|what| format!("  - 0 {what}")));
    }
    for what in exempt.sets.keys() {
        match material.iter().find(|(w, _)| w == what) {
            None => lines.push(format!(
                "  - {MATERIAL_EXEMPT}: `{what}` no es un conjunto de este test ({})",
                material
                    .iter()
                    .map(|(w, _)| format!("`{w}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
            Some((_, count)) if *count > 0 => lines.push(format!(
                "  - borrar de {MATERIAL_EXEMPT}: {} | {what} ({count} elementos: la exención ya \
                 no hace falta)",
                exempt.id
            )),
            Some(_) => {}
        }
    }
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// Problemas de formato de `material-exempt.txt`: tres campos no vacíos, un
/// test de `tests` (los que llaman a `assert_no_violations`) y sin
/// `(test, conjunto)` repetidos.
pub fn exemption_problems(text: &str, tests: &std::collections::BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (number, line) in text.lines().enumerate() {
        let Some(fields) = exemption_fields(line) else {
            continue;
        };
        let at = format!("{MATERIAL_EXEMPT}:{}", number + 1);
        if fields.len() != 3 || fields.iter().any(|f| f.is_empty()) {
            problems.push(format!(
                "{at}: formato `<test> | <conjunto> | <motivo>`, los tres no vacíos"
            ));
        } else if !tests.contains(fields[0]) {
            problems.push(format!(
                "{at}: `{}` no es un test de tools/architecture que revise material \
                 (`assert_no_violations`)",
                fields[0]
            ));
        } else if !seen.insert((fields[0], fields[1])) {
            problems.push(format!("{at}: `{} | {}` repetida", fields[0], fields[1]));
        }
    }
    problems
}

/// Línea base del trinquete: `tools/architecture/baseline.txt`.
pub const BASELINE: &str = "baseline.txt";

/// Clave de una violación en la línea base: lo que va antes del primer `:`.
pub fn location(violation: &str) -> &str {
    violation.split(':').next().unwrap_or(violation).trim()
}

/// Rutas registradas para `id` en el texto de una línea base. Formato de cada
/// línea: `<test> <clave>`; `#` empieza un comentario de línea completa.
/// Entradas de un test en la línea base: clave → violaciones admitidas.
pub type Baseline = BTreeMap<String, usize>;

/// Clave de una violación de dependencias: manifiesto, sección y paquete.
///
/// Sin espacios: la línea base separa sus campos por espacios, y la sección
/// de `[target.'cfg(target_os = "linux")'.dependencies]` los tiene.
pub fn dependency_key(dir: &Path, section: &str, dep: &str) -> String {
    let section: String = section.split_whitespace().collect();
    format!("{}/Cargo.toml#{section}.{dep}", dir.display())
}

pub fn parse_baseline(text: &str, id: &str) -> Baseline {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once(char::is_whitespace))
        .filter(|(test, _)| *test == id)
        .map(|(_, rest)| {
            let mut parts = rest.split_whitespace();
            let key = parts.next().unwrap_or_default().to_string();
            let count = parts.next().and_then(|n| n.parse().ok()).unwrap_or(1);
            (key, count)
        })
        .collect()
}

/// Informe del trinquete; vacío si cada violación está en `baseline` y cada
/// entrada de `baseline` sigue violando. Cada línea empieza por `  - `, que es
/// lo que el hook `PostToolUse` devuelve al agente.
pub fn ratchet_report(id: &str, baseline: &Baseline, violations: &[String]) -> String {
    let mut by_key: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
    for v in violations {
        by_key.entry(location(v)).or_default().push(v);
    }

    let mut new = Vec::new();
    let mut over = Vec::new();
    for (key, found) in &by_key {
        match baseline.get(*key) {
            None => new.extend(found.iter().copied()),
            Some(&allowed) if found.len() > allowed => over.push((*key, found, allowed)),
            Some(_) => {}
        }
    }
    let mut fixed = Vec::new();
    let mut lower = Vec::new();
    for (key, &allowed) in baseline {
        match by_key.get(key.as_str()).map(Vec::len) {
            None => fixed.push(key),
            Some(n) if n < allowed => lower.push((key, n)),
            Some(_) => {}
        }
    }

    let mut lines = Vec::new();
    if !new.is_empty() || !over.is_empty() {
        lines.push(format!(
            "  - violaciones nuevas: corregirlas; {BASELINE} no se agranda"
        ));
    }
    for v in &new {
        lines.push(format!("  - {v}"));
    }
    for (key, found, allowed) in &over {
        lines.push(format!(
            "  - {key}: {} violaciones y {BASELINE} admite {allowed}",
            found.len()
        ));
        for v in found.iter() {
            lines.push(format!("  - {v}"));
        }
    }
    for key in &fixed {
        lines.push(format!("  - borrar de {BASELINE}: {id} {key}"));
    }
    for (key, n) in &lower {
        lines.push(format!("  - actualizar en {BASELINE}: {id} {key} {n}"));
    }
    if !new.is_empty() && !fixed.is_empty() {
        lines.push(format!(
            "  - ¿Se movió o renombró un archivo? {BASELINE} no sigue los movimientos: \
             corregir en el lugar, borrar la entrada y después mover."
        ));
    }
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// Informe completo de un test, vacío si pasa: el material contra las
/// exenciones de `dir/material-exempt.txt` y las violaciones contra
/// `dir/baseline.txt`. `assert_no_violations` lo llama con
/// `tools/architecture` y `ARCH_REQUIRE_MATERIAL`; los tests, con un fixture.
pub fn verdict(
    dir: &Path,
    id: &str,
    rule: &str,
    material: &[(&str, usize)],
    violations: &[String],
    required: bool,
) -> String {
    let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap_or_default();
    let rule_id = rule.split(':').next().unwrap_or(rule);
    for (what, count) in material {
        eprintln!("{rule_id}: revisó {count} {what}");
    }
    let exempt = parse_exemptions(&read(MATERIAL_EXEMPT), id);
    for (what, reason) in &exempt.sets {
        eprintln!("{rule_id}: {what} exento por {MATERIAL_EXEMPT}: {reason}");
    }
    let baseline = parse_baseline(&read(BASELINE), id);
    let tolerated: usize = baseline
        .iter()
        .map(|(key, allowed)| {
            violations
                .iter()
                .filter(|v| location(v) == key)
                .count()
                .min(*allowed)
        })
        .sum();
    if tolerated > 0 {
        eprintln!("{rule_id}: {tolerated} violaciones toleradas por {BASELINE}");
    }
    material_report(material, &exempt, required) + &ratchet_report(id, &baseline, violations)
}

/// Entradas de `baseline.txt` que tolerarían `violations`, con el prefijo
/// `baseline: `.
pub fn baseline_lines(id: &str, violations: &[String]) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for v in violations {
        *counts.entry(location(v)).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(key, n)| match n {
            1 => format!("baseline: {id} {key}"),
            n => format!("baseline: {id} {key} {n}"),
        })
        .collect()
}

/// Variable que imprime, por test, las entradas de `baseline.txt` que
/// tolerarían lo que encontró (`baseline: <test> <clave> [n]`). Para volver a
/// llenar la línea base (adopción o sincronización). No cambia el resultado:
/// el test falla igual, así que olvidarla activa no apaga el trinquete.
pub const BASELINE_PRINT: &str = "ARCH_BASELINE_PRINT";

/// Bloque que `assert_no_violations` escribe con `ARCH_BASELINE_PRINT`.
/// Vacío salvo con `1`. Un solo bloque, para escribirlo de una vez: con
/// `--nocapture`, los tests en paralelo escriben a la vez en stderr.
pub fn baseline_print(flag: Option<&str>, id: &str, violations: &[String]) -> String {
    if flag != Some("1") {
        return String::new();
    }
    baseline_lines(id, violations)
        .iter()
        .map(|line| format!("{line}\n"))
        .collect()
}

/// Cierra un test de arquitectura con trinquete sobre la línea base.
///
/// - `material`: cada conjunto que recorrió la regla, `(qué, cuántos)`. Se
///   informa siempre (visible con `--nocapture`). Con `ARCH_REQUIRE_MATERIAL=1`,
///   un conjunto vacío es un fallo que nombra la regla y lo que faltó, salvo
///   que `material-exempt.txt` lo exima (`material_report`).
/// - `id`: el nombre de la función del test, primera columna de `baseline.txt`.
/// - `violations`: lo que la regla encontró mal. Cada una empieza por su clave
///   (la ruta, o `ruta/Cargo.toml#dep`) seguida de `:`.
///
/// Trinquete: falla si aparece una violación cuya clave no está en la línea
/// base, o si una entrada de la línea base ya no viola. Así solo se achica.
pub fn assert_no_violations(
    id: &str,
    rule: &str,
    material: &[(&str, usize)],
    violations: Vec<String>,
) {
    let flag = std::env::var(BASELINE_PRINT).ok();
    let block = baseline_print(flag.as_deref(), id, &violations);
    if !block.is_empty() {
        use std::io::Write;
        // Una sola escritura: que otro test no parta una línea.
        std::io::stderr()
            .lock()
            .write_all(block.as_bytes())
            .expect("invariante: stderr escribible");
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let report = verdict(dir, id, rule, material, &violations, material_required());
    assert!(report.is_empty(), "\n{rule}\n{report}");
}

/// `CreateCommunity` → `create_community`.
///
/// Agrupa las siglas: `VerifyHTTPToken` → `verify_http_token`. Corta antes de
/// una mayúscula que sigue a una minúscula, y antes de la última de una sigla
/// si la sigue una minúscula.
pub fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_uppercase() && i > 0 {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
            if prev.is_lowercase() || (prev.is_uppercase() && next_lower) {
                out.push('_');
            }
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// ¿El atributo es un `cfg` que exige `test`? `cfg(test)` y `cfg(all(…, test, …))`
/// sí; `cfg(any(test, feature = "testing"))` no, porque compila sin `test`.
pub fn requires_test(attr: &syn::Attribute) -> bool {
    fn predicate(meta: &syn::Meta) -> bool {
        match meta {
            syn::Meta::Path(p) => p.is_ident("test"),
            syn::Meta::List(l) if l.path.is_ident("all") => l
                .parse_args_with(
                    syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
                )
                .is_ok_and(|args| args.iter().any(predicate)),
            _ => false,
        }
    }
    attr.path().is_ident("cfg")
        && attr
            .parse_args::<syn::Meta>()
            .is_ok_and(|meta| predicate(&meta))
}

/// Rangos de líneas bajo `#[cfg(test)]` y archivos de módulos `#[cfg(test)] mod x;`.
pub struct TestOnly<'a> {
    pub file: &'a Path,
    pub lines: Vec<(usize, usize)>,
    pub files: Vec<PathBuf>,
    /// Qué `cfg` marca código de test: `requires_test` (solo compila con
    /// `test`) o `mentions_test` (también los dobles de `feature = "testing"`).
    pub is_test: fn(&syn::Attribute) -> bool,
}

/// ¿El atributo es un `cfg` que exige o habilita `test`? `cfg(test)`,
/// `cfg(all(test, …))` y `cfg(any(test, feature = "testing"))` sí: son los
/// tests y sus dobles. `cfg(not(test))` no: compila solo en producción.
pub fn mentions_test(attr: &syn::Attribute) -> bool {
    fn predicate(meta: &syn::Meta) -> bool {
        match meta {
            syn::Meta::Path(p) => p.is_ident("test"),
            syn::Meta::List(l) if l.path.is_ident("all") || l.path.is_ident("any") => l
                .parse_args_with(
                    syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
                )
                .is_ok_and(|args| args.iter().any(predicate)),
            _ => false,
        }
    }
    attr.path().is_ident("cfg")
        && attr
            .parse_args::<syn::Meta>()
            .is_ok_and(|meta| predicate(&meta))
}

impl TestOnly<'_> {
    fn mark(&mut self, attrs: &[syn::Attribute], span: proc_macro2::Span) {
        if attrs.iter().any(self.is_test) {
            self.lines.push((span.start().line, span.end().line));
        }
    }

    /// Directorio donde viven los submódulos de este archivo.
    fn module_dir(&self) -> PathBuf {
        let dir = self
            .file
            .parent()
            .expect("invariante: archivo en un directorio");
        match self.file.file_stem().and_then(|s| s.to_str()) {
            Some("lib" | "main" | "mod") => dir.to_path_buf(),
            Some(stem) => dir.join(stem),
            None => dir.to_path_buf(),
        }
    }
}

impl<'ast> syn::visit::Visit<'ast> for TestOnly<'_> {
    fn visit_item(&mut self, node: &'ast syn::Item) {
        let attrs = match node {
            syn::Item::Const(i) => &i.attrs,
            syn::Item::Enum(i) => &i.attrs,
            syn::Item::Fn(i) => &i.attrs,
            syn::Item::Impl(i) => &i.attrs,
            syn::Item::Macro(i) => &i.attrs,
            syn::Item::Mod(i) => &i.attrs,
            syn::Item::Static(i) => &i.attrs,
            syn::Item::Struct(i) => &i.attrs,
            syn::Item::Trait(i) => &i.attrs,
            syn::Item::Use(i) => &i.attrs,
            _ => {
                syn::visit::visit_item(self, node);
                return;
            }
        };
        self.mark(attrs, syn::spanned::Spanned::span(node));
        if let syn::Item::Mod(m) = node
            && m.content.is_none()
            && attrs.iter().any(self.is_test)
        {
            let dir = self.module_dir();
            let name = m.ident.to_string();
            self.files.push(dir.join(format!("{name}.rs")));
            self.files.push(dir.join(&name)); // `x/mod.rs` y los submódulos de `x.rs`
        }
        syn::visit::visit_item(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.mark(&node.attrs, syn::spanned::Spanned::span(node));
        syn::visit::visit_impl_item_fn(self, node);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.mark(&node.attrs, syn::spanned::Spanned::span(node));
        syn::visit::visit_trait_item_fn(self, node);
    }

    fn visit_stmt(&mut self, node: &'ast syn::Stmt) {
        if let syn::Stmt::Local(l) = node {
            self.mark(&l.attrs, syn::spanned::Spanned::span(node));
        } else if let syn::Stmt::Macro(m) = node {
            self.mark(&m.attrs, syn::spanned::Spanned::span(node));
        }
        syn::visit::visit_stmt(self, node);
    }
}

/// Lo que compila solo con `test` en los archivos de un crate (`files`, sus
/// `src`): los archivos enteros (`#![cfg(test)]` y los de un `#[cfg(test)] mod
/// x;`) y, en los demás, los rangos de líneas bajo un `cfg` de test.
pub struct TestCode {
    files: Vec<PathBuf>,
    lines: BTreeMap<PathBuf, Vec<(usize, usize)>>,
}

impl TestCode {
    pub fn of(files: &[PathBuf], is_test: fn(&syn::Attribute) -> bool) -> Self {
        use syn::visit::Visit;
        let mut code = Self {
            files: Vec::new(),
            lines: BTreeMap::new(),
        };
        for file in files {
            let syntax = parse(file);
            if syntax.attrs.iter().any(is_test) {
                code.files.push(file.clone());
            }
            let mut test_only = TestOnly {
                file,
                lines: Vec::new(),
                files: Vec::new(),
                is_test,
            };
            test_only.visit_file(&syntax);
            code.files.append(&mut test_only.files);
            code.lines.insert(file.clone(), test_only.lines);
        }
        code
    }

    /// ¿El archivo entero es de test?
    pub fn is_test_file(&self, file: &Path) -> bool {
        self.files.iter().any(|t| file.starts_with(t))
    }

    /// ¿La línea de `file` es de test?
    pub fn is_test_line(&self, file: &Path, line: usize) -> bool {
        self.is_test_file(file)
            || self
                .lines
                .get(file)
                .is_some_and(|l| l.iter().any(|(a, b)| (*a..=*b).contains(&line)))
    }
}
