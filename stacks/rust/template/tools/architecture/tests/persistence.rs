//! Persistencia por contexto (PER-1, PER-2, PER-4).
//!
//! Un crate `contexts/{ctx}/infrastructure-{tecnología}` es la infraestructura
//! de `{ctx}` para esa tecnología: el único lugar donde se declara un driver de
//! base o su contenedor de pruebas (PER-4). Si declara un driver, necesita un
//! ADR de persistencia vigente que nombre su contexto y su tecnología (PER-1).

mod common;

use common::{
    Crate, Layer, assert_no_violations, crates, crates_at, declared_dependencies, dependency_key,
    dependency_names, relative, root, workspace_dependencies_at, workspace_members_at,
};
use std::path::{Path, PathBuf};

/// Familias de drivers de base, clientes de almacén, pools, migradores y
/// contenedores de prueba (PER-4). Cuenta el paquete real (no la clave del
/// manifiesto) que es uno de estos nombres o empieza con él seguido de `-` o
/// `_`: `sqlx` cubre `sqlx-postgres`; `testcontainers`, `testcontainers-modules`.
const DRIVER_FAMILIES: &[&str] = &[
    "sqlx",
    "postgres",
    "tokio-postgres",
    "deadpool",
    "bb8",
    "r2d2",
    "diesel",
    "sea-orm",
    "sea-query",
    "refinery",
    "mongodb",
    "redis",
    "fred",
    "rusqlite",
    "libsql",
    "mysql",
    "tiberius",
    "scylla",
    "surrealdb",
    "testcontainers",
];

fn is_driver(package: &str) -> bool {
    DRIVER_FAMILIES.iter().any(|family| {
        package == *family
            || package
                .strip_prefix(family)
                .is_some_and(|rest| rest.starts_with(['-', '_']))
    })
}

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

/// `(sección, paquete)` de cada driver que declara un manifiesto.
fn drivers_of(manifest: &toml::Table, workspace: &toml::Table) -> Vec<(String, String)> {
    declared_dependencies(manifest)
        .into_iter()
        .map(|(section, _, _)| section)
        .zip(dependency_names(manifest, workspace))
        .filter(|(_, package)| is_driver(package))
        .collect()
}

/// Violaciones de PER-4, crates de tecnología y crates fuera de ella.
///
/// Recorre los crates clasificados y, además, los miembros del workspace que
/// no tienen capa (`tools/*`, `xtask`): un pool compartido no se esconde ahí.
fn driver_violations(root: &Path, all: &[Crate]) -> (Vec<String>, usize, usize) {
    let workspace = workspace_dependencies_at(root);
    let (with_technology, others): (Vec<&Crate>, Vec<&Crate>) =
        all.iter().partition(|c| technology(c).is_some());
    let unclassified: Vec<(PathBuf, toml::Table)> = workspace_members_at(root)
        .into_iter()
        .filter(|(dir, _)| !all.iter().any(|c| same_dir(&c.dir, dir)))
        .collect();

    let mut violations = Vec::new();
    for c in &others {
        for (section, package) in drivers_of(&c.manifest, &workspace) {
            violations.push(format!(
                "{}: {} ({:?}) declara el driver `{package}`",
                dependency_key(Path::new(&relative(&c.dir)), &section, &package),
                c.name,
                c.layer
            ));
        }
    }
    for (dir, manifest) in &unclassified {
        for (section, package) in drivers_of(manifest, &workspace) {
            violations.push(format!(
                "{}: miembro sin capa declara el driver `{package}`",
                dependency_key(Path::new(&relative(dir)), &section, &package)
            ));
        }
    }
    violations.sort();
    // Un contexto legacy aparece una vez por capa virtual con el mismo
    // manifiesto: una violación por clave.
    violations.dedup();
    (
        violations,
        with_technology.len(),
        others.len() + unclassified.len(),
    )
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Un ADR de `docs/adr/`: su ruta relativa y su texto.
struct Adr {
    path: String,
    text: String,
}

/// Texto sin reemplazar de la plantilla: `<…>`.
fn is_placeholder(cell: &str) -> bool {
    let cell = cell.trim();
    cell.starts_with('<') && cell.ends_with('>')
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

    /// Ni `Reemplazado` ni con un `Reemplazado por` (la plantilla obliga a
    /// reemplazar un ADR en vez de reescribirlo).
    fn is_current(&self) -> bool {
        let state = self.field("Estado").unwrap_or_default();
        let replaced_by = self.field("Reemplazado por").unwrap_or_default();
        !state.contains("reemplazado")
            && (replaced_by.is_empty() || replaced_by == "ninguno" || is_placeholder(&replaced_by))
    }

    fn is_persistence_of(&self, context: &str) -> bool {
        self.field("Tema").as_deref() == Some("persistencia")
            && self
                .field("Contextos")
                .is_some_and(|c| !is_placeholder(&c) && c.contains(&format!("`{context}`")))
    }

    /// Cuerpo de la sección `## {heading}`.
    fn section(&self, heading: &str) -> String {
        let mut inside = false;
        let mut body = Vec::new();
        for line in self.text.lines() {
            if let Some(title) = line.strip_prefix("## ") {
                inside = title.trim() == heading;
                continue;
            }
            if inside {
                body.push(line);
            }
        }
        body.join("\n")
    }

    /// Filas de datos de la tabla de una sección, sin encabezado, separador ni
    /// filas de ejemplo de la plantilla.
    fn table_rows(&self, heading: &str) -> usize {
        let rows: Vec<String> = self
            .section(heading)
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with('|'))
            .filter(|l| !l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')))
            .map(str::to_string)
            .collect();
        rows.iter()
            .skip(1)
            .filter(|row| !row.trim_matches('|').split('|').any(is_placeholder))
            .count()
    }

    /// La sección «Decisión» nombra la tecnología (`postgres` en «PostgreSQL»).
    fn decides(&self, technology: &str) -> bool {
        self.section("Decisión").to_lowercase().contains(technology)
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

/// Violaciones de PER-1 y crates de persistencia revisados: los crates de
/// tecnología que declaran un driver (uno sin driver, como un gateway en su
/// propio crate, no persiste).
fn adr_violations(root: &Path, all: &[Crate]) -> (Vec<String>, usize) {
    let workspace = workspace_dependencies_at(root);
    let adrs = adrs(root);
    let mut checked = 0;
    let mut violations = Vec::new();
    for krate in all {
        let Some(technology) = technology(krate) else {
            continue;
        };
        if drivers_of(&krate.manifest, &workspace).is_empty() {
            continue;
        }
        checked += 1;
        let context = krate
            .context
            .as_deref()
            .expect("invariante: un crate de tecnología tiene contexto");
        let key = relative(&krate.dir);
        let current: Vec<&Adr> = adrs
            .iter()
            .filter(|a| a.is_current() && a.is_persistence_of(context))
            .collect();
        if current.is_empty() {
            violations.push(format!(
                "{key}: ningún ADR vigente de docs/adr/ tiene `Tema` persistencia y nombra \
                 `{context}` en `Contextos`"
            ));
            continue;
        }
        let Some(adr) = current.iter().find(|a| a.decides(&technology)) else {
            violations.push(format!(
                "{key}: ningún ADR de persistencia vigente de `{context}` nombra `{technology}` \
                 en «Decisión» ({})",
                current
                    .iter()
                    .map(|a| a.path.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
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

fn fixture() -> PathBuf {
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
fn per_4_drivers_are_recognized_by_family() {
    for driver in [
        "sqlx",
        "sqlx-postgres",
        "tokio-postgres",
        "deadpool-postgres",
        "r2d2_postgres",
        "diesel_migrations",
        "sea-orm-migration",
        "testcontainers-modules",
    ] {
        assert!(is_driver(driver), "{driver}");
    }
    for other in ["serde", "postgresql", "redistribute", "tokio"] {
        assert!(!is_driver(other), "{other}");
    }
}

#[test]
fn per_4_database_drivers_only_in_technology_infrastructure() {
    let all = crates();
    let (violations, technology, others) = driver_violations(&root(), &all);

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

/// La infraestructura en memoria (por paquete real, en `[dev-dependencies]` y
/// en `[target.…]`), un miembro sin capa y el composition root no declaran
/// drivers; los crates de tecnología, sí.
#[test]
fn per_4_drivers_are_checked_in_the_persistence_fixture() {
    let root = fixture();
    let (violations, technology, _) = driver_violations(&root, &crates_at(&root));

    let base = "tools/architecture/tests/fixtures/persistence";
    assert_eq!(technology, 5, "{violations:#?}");
    assert_eq!(
        violations,
        [
            format!(
                "{base}/apps/server/Cargo.toml#dependencies.sqlx: server (Bootstrap) declara el \
                 driver `sqlx`"
            ),
            format!(
                "{base}/contexts/iam/infrastructure/Cargo.toml#dependencies.sqlx-postgres: \
                 iam-infrastructure (Infrastructure) declara el driver `sqlx-postgres`"
            ),
            format!(
                "{base}/contexts/iam/infrastructure/Cargo.toml#dev-dependencies.testcontainers: \
                 iam-infrastructure (Infrastructure) declara el driver `testcontainers`"
            ),
            format!(
                "{base}/contexts/iam/infrastructure/Cargo.toml#target.'cfg(unix)'.dependencies.redis: \
                 iam-infrastructure (Infrastructure) declara el driver `redis`"
            ),
            format!(
                "{base}/tools/seed/Cargo.toml#dependencies.sqlx: miembro sin capa declara el \
                 driver `sqlx`"
            ),
        ]
    );
}

#[test]
fn per_1_persistence_crates_have_an_adr() {
    let all = crates();
    let (violations, technology) = adr_violations(&root(), &all);

    assert_no_violations(
        "per_1_persistence_crates_have_an_adr",
        "PER-1: cada contexts/{ctx}/infrastructure-{tecnología} con un driver tiene en docs/adr/ \
         un ADR vigente con `Tema` persistencia, `{ctx}` en `Contextos`, la tecnología en \
         «Decisión», y filas en las alternativas y en los disparadores",
        &[("crates de infraestructura por tecnología", technology)],
        violations,
    );
}

/// - `billing`: 0001 está completo y vigente; 0000, reemplazado e
///   incompleto, no cuenta. `billing-infrastructure-stripe` no tiene driver.
/// - `iam`: 0002 no tiene disparadores y solo decide PostgreSQL, así que
///   `infrastructure-mongo` necesita el suyo.
/// - `shop`: 0003 es de integración y 0005 es la plantilla sin llenar.
#[test]
fn per_1_adrs_are_checked_in_the_persistence_fixture() {
    let root = fixture();
    let (violations, checked) = adr_violations(&root, &crates_at(&root));

    let base = "tools/architecture/tests/fixtures/persistence/contexts";
    assert_eq!(checked, 4, "{violations:#?}");
    assert_eq!(
        violations,
        [
            format!(
                "{base}/iam/infrastructure-mongo: ningún ADR de persistencia vigente de `iam` \
                 nombra `mongo` en «Decisión» (docs/adr/0002-persistencia-iam.md)"
            ),
            format!(
                "{base}/iam/infrastructure-postgres: el ADR de persistencia de `iam` \
                 (docs/adr/0002-persistencia-iam.md) no tiene filas en «Disparadores de \
                 reevaluación»"
            ),
            format!(
                "{base}/shop/infrastructure-mongo: ningún ADR vigente de docs/adr/ tiene `Tema` \
                 persistencia y nombra `shop` en `Contextos`"
            ),
        ]
    );
}

/// Un puente se llama `{consumidor}-{proveedor}`, con dos contextos distintos
/// que existen; si el nombre admite dos lecturas, no se adivina.
#[test]
fn per_2_a_bridge_names_two_existing_contexts() {
    let contexts: Vec<String> = ["a", "a-b", "b-c", "billing", "c", "iam", "shop-admin"]
        .map(String::from)
        .to_vec();
    let pairs = |name: &str| common::bridge_pairs(name, &contexts);

    assert_eq!(pairs("billing-iam"), [("billing".into(), "iam".into())]);
    assert_eq!(
        pairs("shop-admin-iam"),
        [("shop-admin".into(), "iam".into())]
    );
    assert!(pairs("billing-billing").is_empty());
    assert!(pairs("billing-orders").is_empty());
    assert!(pairs("iam").is_empty());
    assert_eq!(
        pairs("a-b-c"),
        [("a".into(), "b-c".into()), ("a-b".into(), "c".into())]
    );
}

/// Palabras de un archivo SQL, en minúsculas, sin comentarios `--` ni comillas,
/// separadas por espacios, paréntesis, comas y punto y coma.
fn sql_words(text: &str) -> Vec<String> {
    // Sin comentarios de bloque `/* … */`.
    let mut without_blocks = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        without_blocks.push_str(&rest[..start]);
        rest = rest[start..]
            .find("*/")
            .map_or("", |end| &rest[start + end + 2..]);
    }
    without_blocks.push_str(rest);
    without_blocks
        .lines()
        .map(|line| line.split("--").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .replace(['(', ')', ',', ';', '"'], " ")
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

/// Tablas que crea (`CREATE TABLE [IF NOT EXISTS] t`) y que referencia
/// (`REFERENCES t`) una lista de palabras SQL.
fn tables(words: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut created, mut referenced) = (Vec::new(), Vec::new());
    for (i, word) in words.iter().enumerate() {
        // `CREATE [UNLOGGED | TEMP | TEMPORARY] TABLE`.
        let creates = (i > 0 && words[i - 1] == "create")
            || (i > 1
                && words[i - 2] == "create"
                && matches!(words[i - 1].as_str(), "unlogged" | "temp" | "temporary"));
        if word == "table" && creates {
            let skip = if words.get(i + 1).is_some_and(|w| w == "if") {
                4
            } else {
                1
            };
            created.extend(words.get(i + skip).cloned());
        }
        if word == "references" {
            referenced.extend(words.get(i + 1).cloned());
        }
    }
    // Un esquema en un solo lado (`public.accounts` y `accounts`) no separa
    // tablas: se compara por el último segmento.
    let last = |t: &String| t.rsplit('.').next().unwrap_or(t).to_string();
    (
        created.iter().map(last).collect(),
        referenced.iter().map(last).collect(),
    )
}

/// Violaciones de PER-2 en las migraciones y archivos de migración revisados.
/// Las tablas propias se juntan de todas las migraciones del crate, en orden.
fn foreign_key_violations(all: &[Crate]) -> (Vec<String>, usize) {
    let mut violations = Vec::new();
    let mut files = 0;
    for krate in all.iter().filter(|c| technology(c).is_some()) {
        // Todo `*.sql` bajo `migrations/`, a cualquier profundidad (diesel usa
        // un directorio por migración con `up.sql`).
        fn sql_files(dir: &Path, out: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for path in entries.filter_map(Result::ok).map(|e| e.path()) {
                if path.is_dir() {
                    sql_files(&path, out);
                } else if path.extension().is_some_and(|e| e == "sql") {
                    out.push(path);
                }
            }
        }
        let mut migrations = Vec::new();
        sql_files(&krate.dir.join("migrations"), &mut migrations);
        migrations.sort();
        let parsed: Vec<(PathBuf, Vec<String>, Vec<String>)> = migrations
            .into_iter()
            .map(|path| {
                let text = std::fs::read_to_string(&path).expect("invariante: migración legible");
                let (created, referenced) = tables(&sql_words(&text));
                (path, created, referenced)
            })
            .collect();
        let own: Vec<&String> = parsed.iter().flat_map(|(_, created, _)| created).collect();
        for (path, _, referenced) in &parsed {
            files += 1;
            for table in referenced.iter().filter(|t| !own.contains(t)) {
                violations.push(format!(
                    "{}: {} referencia `{table}`, que no crean sus migraciones (PER-2: entre \
                     contextos, solo identidad)",
                    relative(path),
                    krate.name
                ));
            }
        }
    }
    violations.sort();
    (violations, files)
}

#[test]
fn per_2_migrations_reference_only_their_own_tables() {
    let (violations, files) = foreign_key_violations(&crates());

    assert_no_violations(
        "per_2_migrations_reference_only_their_own_tables",
        "PER-2: una migración de contexts/{ctx}/infrastructure-{tecnología} solo crea claves \
         foráneas hacia tablas que crean las migraciones de ese mismo crate",
        &[("archivos de migración", files)],
        violations,
    );
}

/// `iam` referencia sus propias tablas (también con `public.`, entre comillas
/// y creadas `UNLOGGED`) y la de otro contexto (`communities`), también desde
/// una migración en un directorio (diesel). Los comentarios no cuentan.
#[test]
fn per_2_foreign_keys_are_checked_in_the_persistence_fixture() {
    let (violations, files) = foreign_key_violations(&crates_at(&fixture()));

    let base = "tools/architecture/tests/fixtures/persistence/contexts/iam/infrastructure-postgres";
    let tail = "iam-infrastructure-postgres referencia `communities`, que no crean sus migraciones \
                (PER-2: entre contextos, solo identidad)";
    assert_eq!(files, 3, "{violations:#?}");
    assert_eq!(
        violations,
        [
            format!("{base}/migrations/20260102000000_link_communities.sql: {tail}"),
            format!("{base}/migrations/20260103000000_add_roles/up.sql: {tail}"),
        ]
    );
}
