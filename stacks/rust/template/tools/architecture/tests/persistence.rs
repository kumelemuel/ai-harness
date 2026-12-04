//! Persistencia por contexto (PER-1, PER-4).
//!
//! Un crate `contexts/{ctx}/infrastructure-{tecnología}` es la infraestructura
//! de `{ctx}` para esa tecnología: el único lugar donde se declara un driver de
//! base o su contenedor de pruebas (PER-4), y cada uno necesita un ADR de
//! persistencia que nombre su contexto (PER-1).

mod common;

use common::{
    Crate, Layer, assert_no_violations, crates, crates_at, dependency_key, relative, root,
};
use std::path::Path;

/// Drivers de base, clientes de almacén y contenedores de prueba (PER-4).
/// Se compara el paquete real, no la clave del manifiesto.
const DATABASE_DRIVERS: &[&str] = &[
    "sqlx",
    "sqlx-core",
    "tokio-postgres",
    "postgres",
    "deadpool-postgres",
    "bb8-postgres",
    "diesel",
    "diesel-async",
    "sea-orm",
    "sea-query",
    "mongodb",
    "redis",
    "deadpool-redis",
    "rusqlite",
    "mysql",
    "mysql_async",
    "scylla",
    "testcontainers",
    "testcontainers-modules",
];

/// `postgres` para `contexts/{ctx}/infrastructure-postgres`; `None` para el
/// resto, incluida la infraestructura en memoria del contexto.
fn technology(krate: &Crate) -> Option<String> {
    if krate.layer != Layer::Infrastructure || krate.context.is_none() {
        return None;
    }
    let dir = krate.dir.file_name()?.to_str()?;
    dir.strip_prefix("infrastructure-")
        .filter(|tech| !tech.is_empty())
        .map(str::to_string)
}

/// Violaciones de PER-4, crates de tecnología y crates fuera de ella.
fn driver_violations(all: &[Crate]) -> (Vec<String>, usize, usize) {
    let (with_technology, others): (Vec<&Crate>, Vec<&Crate>) =
        all.iter().partition(|c| technology(c).is_some());
    let mut violations: Vec<String> = others
        .iter()
        .flat_map(|c| {
            c.sectioned_dependencies()
                .into_iter()
                .filter(|(_, dep)| DATABASE_DRIVERS.contains(&dep.as_str()))
                .map(move |(section, dep)| {
                    format!(
                        "{}: {} ({:?}) declara el driver `{dep}`",
                        dependency_key(Path::new(&relative(&c.dir)), &section, &dep),
                        c.name,
                        c.layer
                    )
                })
        })
        .collect();
    violations.sort();
    (violations, with_technology.len(), others.len())
}

/// Un ADR de `docs/adr/`: su ruta relativa y su texto.
struct Adr {
    path: String,
    text: String,
}

impl Adr {
    /// Valor de un campo de la tabla de cabecera (`| Tema | persistencia |`).
    fn field(&self, name: &str) -> Option<String> {
        self.text.lines().find_map(|line| {
            let cells: Vec<&str> = line
                .trim()
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .collect();
            (cells.len() == 2 && cells[0] == name).then(|| cells[1].to_lowercase())
        })
    }

    fn is_persistence_of(&self, context: &str) -> bool {
        self.field("Tema")
            .is_some_and(|t| t.contains("persistencia"))
            && self
                .field("Contextos")
                .is_some_and(|c| c.contains(&format!("`{context}`")))
    }

    /// Filas de datos de la tabla de la sección `heading` (sin encabezado ni separador).
    fn table_rows(&self, heading: &str) -> usize {
        let mut inside = false;
        let mut rows = Vec::new();
        for line in self.text.lines() {
            if let Some(title) = line.strip_prefix("## ") {
                inside = title.trim() == heading;
                continue;
            }
            let line = line.trim();
            if inside && line.starts_with('|') {
                let separator = line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
                if !separator {
                    rows.push(line);
                }
            }
        }
        rows.len().saturating_sub(1)
    }
}

fn adrs(root: &Path) -> Vec<Adr> {
    let Ok(entries) = std::fs::read_dir(root.join("docs/adr")) else {
        return Vec::new();
    };
    let mut found: Vec<Adr> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .map(|p| Adr {
            path: format!(
                "docs/adr/{}",
                p.file_name()
                    .expect("invariante: archivo con nombre")
                    .to_string_lossy()
            ),
            text: std::fs::read_to_string(&p).expect("invariante: ADR legible"),
        })
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// Violaciones de PER-1 y crates de tecnología revisados.
fn adr_violations(root: &Path, all: &[Crate]) -> (Vec<String>, usize) {
    let adrs = adrs(root);
    let mut checked = 0;
    let mut violations = Vec::new();
    for krate in all.iter().filter(|c| technology(c).is_some()) {
        checked += 1;
        let context = krate
            .context
            .as_deref()
            .expect("invariante: un crate de tecnología tiene contexto");
        let key = relative(&krate.dir);
        let Some(adr) = adrs.iter().find(|a| a.is_persistence_of(context)) else {
            violations.push(format!(
                "{key}: ningún ADR de docs/adr/ tiene `Tema` persistencia y nombra `{context}` en `Contextos`"
            ));
            continue;
        };
        for section in ["Alternativas consideradas", "Disparadores de reevaluación"] {
            if adr.table_rows(section) == 0 {
                violations.push(format!(
                    "{key}: el ADR de persistencia de `{context}` ({}) no tiene filas en «{section}»",
                    adr.path
                ));
            }
        }
    }
    violations.sort();
    (violations, checked)
}

fn fixture() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/persistence")
}

fn named<'a>(all: &'a [Crate], name: &str) -> &'a Crate {
    all.iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("invariante: el fixture tiene `{name}`"))
}

#[test]
fn per_4_technology_crates_are_infrastructure_of_their_context() {
    let all = crates_at(&fixture());

    let postgres = named(&all, "iam-infrastructure-postgres");
    let in_memory = named(&all, "iam-infrastructure");
    let mongo = named(&all, "shop-infrastructure-mongo");

    assert_eq!(postgres.layer, Layer::Infrastructure);
    assert_eq!(postgres.context.as_deref(), Some("iam"));
    assert_eq!(technology(postgres).as_deref(), Some("postgres"));
    assert_eq!(technology(mongo).as_deref(), Some("mongo"));
    assert_eq!(technology(in_memory), None);
}

#[test]
fn per_4_database_drivers_only_in_technology_infrastructure() {
    let all = crates();
    let (violations, technology, others) = driver_violations(&all);

    assert_no_violations(
        "per_4_database_drivers_only_in_technology_infrastructure",
        "PER-4: los drivers de base y sus contenedores de prueba solo viven en \
         contexts/{ctx}/infrastructure-{tecnología}",
        &[
            ("crates de infraestructura por tecnología", technology),
            ("crates fuera de la infraestructura por tecnología", others),
        ],
        violations,
    );
}

/// La infraestructura en memoria (también en `[dev-dependencies]`) y el
/// composition root no declaran drivers; los crates de tecnología, sí.
#[test]
fn per_4_drivers_are_checked_in_the_persistence_fixture() {
    let (violations, technology, _) = driver_violations(&crates_at(&fixture()));

    assert_eq!(technology, 3, "{violations:#?}");
    assert_eq!(
        violations,
        [
            "tools/architecture/tests/fixtures/persistence/apps/server/Cargo.toml#dependencies.sqlx: \
             server (Bootstrap) declara el driver `sqlx`",
            "tools/architecture/tests/fixtures/persistence/contexts/iam/infrastructure/Cargo.toml#dev-dependencies.sqlx: \
             iam-infrastructure (Infrastructure) declara el driver `sqlx`",
        ]
    );
}

#[test]
fn per_1_persistence_crates_have_an_adr() {
    let all = crates();
    let (violations, technology) = adr_violations(&root(), &all);

    assert_no_violations(
        "per_1_persistence_crates_have_an_adr",
        "PER-1: cada contexts/{ctx}/infrastructure-{tecnología} tiene en docs/adr/ un ADR con \
         `Tema` persistencia y `{ctx}` en `Contextos`, con alternativas y disparadores",
        &[("crates de infraestructura por tecnología", technology)],
        violations,
    );
}

/// `billing` tiene un ADR completo; el de `iam` no tiene disparadores; ningún
/// ADR de persistencia nombra `shop` (el de integración no cuenta).
#[test]
fn per_1_adrs_are_checked_in_the_persistence_fixture() {
    let root = fixture();
    let (violations, technology) = adr_violations(&root, &crates_at(&root));

    assert_eq!(technology, 3, "{violations:#?}");
    assert_eq!(
        violations,
        [
            "tools/architecture/tests/fixtures/persistence/contexts/iam/infrastructure-postgres: \
             el ADR de persistencia de `iam` (docs/adr/0002-persistencia-iam.md) no tiene filas en \
             «Disparadores de reevaluación»",
            "tools/architecture/tests/fixtures/persistence/contexts/shop/infrastructure-mongo: \
             ningún ADR de docs/adr/ tiene `Tema` persistencia y nombra `shop` en `Contextos`",
        ]
    );
}

/// Un puente se llama `{consumidor}-{proveedor}`, con dos contextos distintos
/// que existen; con nombres con guion, gana el par que existe.
#[test]
fn per_2_a_bridge_names_two_existing_contexts() {
    let contexts: Vec<String> = ["billing", "iam", "shop-admin"].map(String::from).to_vec();

    assert_eq!(
        common::bridge_pair("billing-iam", &contexts),
        Some(("billing".into(), "iam".into()))
    );
    assert_eq!(
        common::bridge_pair("shop-admin-iam", &contexts),
        Some(("shop-admin".into(), "iam".into()))
    );
    assert_eq!(common::bridge_pair("billing-billing", &contexts), None);
    assert_eq!(common::bridge_pair("billing-orders", &contexts), None);
    assert_eq!(common::bridge_pair("iam", &contexts), None);
}
