//! Baterías de contrato y dobles de los puertos salientes (TDD-2, VER-1).
//!
//! - Cada puerto de `application/ports/outbound` tiene su batería en
//!   `testing/contracts/{puerto}.rs`, con la macro `{puerto}_contract`.
//! - Cada adaptador o doble de un puerto saliente corre esa batería: su crate
//!   (en `src/` o en `tests/`) invoca `{puerto}_contract!`.
//! - Cada doble (`Fake`, `Fixed`, `Stub`, `Spy`) de un puerto que puede fallar
//!   (un método nombra `Fault` o `Failure`) tiene `failing()`: el handler
//!   necesita un test para la rama del árbol B.
//!
//! Límites: un puerto se reconoce por su nombre (con los alias de `use … as`
//! del archivo), y si dos contextos declaran el mismo, se toma el del contexto
//! del crate que lo implementa. En un contexto legacy, los `tests/` del crate no
//! pertenecen a ninguna capa y no se leen.

mod common;

use common::{
    Crate, Layer, assert_no_violations, crates, crates_at, declared_dependencies, parse, relative,
    rust_files, snake_case, workspace_members_at,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use syn::visit::Visit;

const DOUBLE_PREFIXES: &[&str] = &["Fake", "Fixed", "Stub", "Spy"];

struct Port {
    context: Option<String>,
    file: PathBuf,
    contracts: Option<PathBuf>,
    fallible: bool,
    /// Declara un alta (`insert`): su batería cubre la unicidad (PER-3).
    inserts: bool,
}

/// Traits de `items`, también dentro de módulos en línea, salvo los de test.
fn traits_of(items: &[syn::Item]) -> Vec<&syn::ItemTrait> {
    let mut found = Vec::new();
    for item in items {
        match item {
            syn::Item::Trait(t) => found.push(t),
            syn::Item::Mod(m) if !m.attrs.iter().any(|a| a.path().is_ident("cfg")) => {
                if let Some((_, inner)) = &m.content {
                    found.extend(traits_of(inner));
                }
            }
            _ => {}
        }
    }
    found
}

#[derive(Default)]
struct Idents(Vec<String>);

impl<'ast> Visit<'ast> for Idents {
    fn visit_ident(&mut self, node: &'ast proc_macro2::Ident) {
        self.0.push(node.to_string());
    }
}

/// ¿Algún método del puerto puede fallar? Su salida nombra `Fault` o `Failure`.
fn is_fallible(port: &syn::ItemTrait) -> bool {
    port.items.iter().any(|item| match item {
        syn::TraitItem::Fn(f) => {
            let mut names = Idents::default();
            names.visit_return_type(&f.sig.output);
            names.0.iter().any(|n| n == "Fault" || n == "Failure")
        }
        _ => false,
    })
}

/// Puertos salientes por nombre. Lee `ports/outbound/` (sin `dtos/`) o
/// `ports/outbound.rs`.
fn outbound_ports(all: &[Crate]) -> BTreeMap<String, Vec<Port>> {
    let mut ports: BTreeMap<String, Vec<Port>> = BTreeMap::new();
    for app in all.iter().filter(|c| c.layer == Layer::Application) {
        let mut files: Vec<PathBuf> = app
            .path("src/ports/outbound")
            .filter(|d| d.is_dir())
            .map(|d| rust_files(&d))
            .unwrap_or_default()
            .into_iter()
            .filter(|f| !f.components().any(|c| c.as_os_str() == "dtos") && !f.ends_with("dtos.rs"))
            .collect();
        files.extend(app.path("src/ports/outbound.rs").filter(|f| f.is_file()));
        let contracts = app.path("src/testing/contracts");
        for file in files {
            for t in traits_of(&parse(&file).items) {
                ports.entry(t.ident.to_string()).or_default().push(Port {
                    context: app.context.clone(),
                    file: file.clone(),
                    contracts: contracts.clone(),
                    fallible: is_fallible(t),
                    inserts: t.items.iter().any(
                        |item| matches!(item, syn::TraitItem::Fn(f) if f.sig.ident == "insert"),
                    ),
                });
            }
        }
    }
    ports
}

/// El puerto `name` visto desde un crate de `context`.
fn port_for<'a>(
    ports: &'a BTreeMap<String, Vec<Port>>,
    name: &str,
    context: Option<&String>,
) -> Option<&'a Port> {
    let candidates = ports.get(name)?;
    candidates
        .iter()
        .find(|p| p.context.as_ref() == context)
        .or_else(|| candidates.first())
}

/// ¿El archivo define `macro_rules! {name}`?
fn defines_macro(file: &syn::File, name: &str) -> bool {
    struct Defs<'n>(&'n str, bool);
    impl<'ast> Visit<'ast> for Defs<'_> {
        fn visit_item_macro(&mut self, node: &'ast syn::ItemMacro) {
            if node.mac.path.is_ident("macro_rules")
                && node.ident.as_ref().is_some_and(|i| i == self.0)
            {
                self.1 = true;
            }
        }
    }
    let mut defs = Defs(name, false);
    defs.visit_file(file);
    defs.1
}

/// Macros invocadas en el archivo (último segmento de la ruta), sin comentarios.
fn invoked_macros(file: &syn::File) -> BTreeSet<String> {
    #[derive(Default)]
    struct Calls(BTreeSet<String>);
    impl<'ast> Visit<'ast> for Calls {
        fn visit_macro(&mut self, node: &'ast syn::Macro) {
            if let Some(last) = node.path.segments.last() {
                self.0.insert(last.ident.to_string());
            }
        }
    }
    let mut calls = Calls::default();
    calls.visit_file(file);
    calls.0
}

/// Alias de `use … as …` del archivo: alias → nombre original.
fn use_aliases(file: &syn::File) -> BTreeMap<String, String> {
    fn walk(tree: &syn::UseTree, out: &mut BTreeMap<String, String>) {
        match tree {
            syn::UseTree::Path(p) => walk(&p.tree, out),
            syn::UseTree::Rename(r) => {
                out.insert(r.rename.to_string(), r.ident.to_string());
            }
            syn::UseTree::Group(g) => g.items.iter().for_each(|t| walk(t, out)),
            _ => {}
        }
    }
    let mut aliases = BTreeMap::new();
    for item in &file.items {
        if let syn::Item::Use(u) = item {
            walk(&u.tree, &mut aliases);
        }
    }
    aliases
}

fn self_name(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
        syn::Type::Reference(r) => self_name(&r.elem),
        _ => None,
    }
}

/// `(trait, tipo)` de cada `impl Trait for Tipo` del archivo, en cualquier
/// lugar (módulos en línea, cuerpos de función), con los alias resueltos. Omite
/// las delegaciones genéricas (`impl<T: P> P for Arc<T>`): no son adaptadores.
fn trait_impls(file: &syn::File) -> Vec<(String, String)> {
    struct Impls<'a>(&'a BTreeMap<String, String>, Vec<(String, String)>);
    impl<'ast> Visit<'ast> for Impls<'_> {
        fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
            if let Some((_, path, _)) = &node.trait_ {
                let params: BTreeSet<String> = node
                    .generics
                    .type_params()
                    .map(|p| p.ident.to_string())
                    .collect();
                let mut idents = Idents::default();
                idents.visit_type(&node.self_ty);
                let generic = idents.0.iter().any(|i| params.contains(i));
                if let (false, Some(ty), Some(last)) =
                    (generic, self_name(&node.self_ty), path.segments.last())
                {
                    let name = last.ident.to_string();
                    let name = self.0.get(&name).cloned().unwrap_or(name);
                    self.1.push((name, ty));
                }
            }
            syn::visit::visit_item_impl(self, node);
        }
    }
    let aliases = use_aliases(file);
    let mut impls = Impls(&aliases, Vec::new());
    impls.visit_file(file);
    impls.1
}

/// `(tipo, función)` de cada `impl Tipo { fn … }` del archivo, en cualquier lugar.
fn inherent_fns(file: &syn::File) -> Vec<(String, String)> {
    #[derive(Default)]
    struct Fns(Vec<(String, String)>);
    impl<'ast> Visit<'ast> for Fns {
        fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
            if let (None, Some(ty)) = (&node.trait_, self_name(&node.self_ty)) {
                for item in &node.items {
                    if let syn::ImplItem::Fn(f) = item {
                        self.0.push((ty.clone(), f.sig.ident.to_string()));
                    }
                }
            }
            syn::visit::visit_item_impl(self, node);
        }
    }
    let mut fns = Fns::default();
    fns.visit_file(file);
    fns.0
}

/// Archivos `src/` y `tests/` de un crate, parseados.
fn files_of(krate: &Crate) -> Vec<(PathBuf, syn::File)> {
    let mut files = krate.files("src");
    files.extend(krate.files("tests"));
    files.sort();
    files.dedup();
    files
        .into_iter()
        .map(|f| {
            let parsed = parse(&f);
            (f, parsed)
        })
        .collect()
}

#[test]
fn tdd_2_outbound_ports_have_a_contract_battery() {
    let ports = outbound_ports(&crates());
    let mut violations = Vec::new();
    let mut count = 0;
    for (name, declared) in &ports {
        for port in declared {
            count += 1;
            let battery = snake_case(name);
            let defined = port
                .contracts
                .as_ref()
                .map(|d| d.join(format!("{battery}.rs")))
                .filter(|b| b.is_file())
                .is_some_and(|b| defines_macro(&parse(&b), &format!("{battery}_contract")));
            if !defined {
                violations.push(format!(
                    "{}: `{name}` — sin batería: `testing/contracts/{battery}.rs` con \
                     `macro_rules! {battery}_contract`",
                    relative(&port.file)
                ));
            }
        }
    }
    assert_no_violations(
        "tdd_2_outbound_ports_have_a_contract_battery",
        "TDD-2: cada puerto saliente tiene su batería de contrato en \
         `testing/contracts/{puerto}.rs`",
        &[("puertos de ports/outbound", count)],
        violations,
    );
}

#[test]
fn tdd_2_port_implementations_run_the_contract_battery() {
    let all = crates();
    let ports = outbound_ports(&all);
    let mut violations = Vec::new();
    let mut implementations = 0;
    for krate in &all {
        let files = files_of(krate);
        let invoked: BTreeSet<String> = files.iter().flat_map(|(_, f)| invoked_macros(f)).collect();
        for (path, file) in &files {
            for (port, ty) in trait_impls(file) {
                if port_for(&ports, &port, krate.context.as_ref()).is_none() {
                    continue;
                }
                implementations += 1;
                let battery = format!("{}_contract", snake_case(&port));
                if !invoked.contains(&battery) {
                    violations.push(format!(
                        "{}: `{ty}` implementa `{port}` y su crate no corre su batería \
                         (`{battery}!` en `src/` o `tests/`)",
                        relative(path)
                    ));
                }
            }
        }
    }
    assert_no_violations(
        "tdd_2_port_implementations_run_the_contract_battery",
        "TDD-2: cada adaptador o doble de un puerto saliente corre su batería de contrato",
        &[("implementaciones de puertos salientes", implementations)],
        violations,
    );
}

#[test]
fn tdd_2_outbound_doubles_can_fail() {
    let all = crates();
    let ports = outbound_ports(&all);
    let mut violations = Vec::new();
    let mut doubles = 0;
    for krate in &all {
        for (path, file) in files_of(krate) {
            let inherent = inherent_fns(&file);
            for (port, ty) in trait_impls(&file) {
                let Some(declared) = port_for(&ports, &port, krate.context.as_ref()) else {
                    continue;
                };
                if !declared.fallible || !DOUBLE_PREFIXES.iter().any(|p| ty.starts_with(p)) {
                    continue;
                }
                doubles += 1;
                if !inherent.iter().any(|(t, f)| *t == ty && f == "failing") {
                    violations.push(format!(
                        "{}: `{ty}` (doble de `{port}`) sin `failing()`: el handler necesita \
                         un `Fault` de este puerto para probar su rama del árbol B",
                        relative(&path)
                    ));
                }
            }
        }
    }
    assert_no_violations(
        "tdd_2_outbound_doubles_can_fail",
        "TDD-2: cada doble de un puerto saliente que puede fallar tiene `failing()`",
        &[("dobles de puertos salientes que pueden fallar", doubles)],
        violations,
    );
}

mod helpers {
    use super::*;

    fn file(code: &str) -> syn::File {
        syn::parse_str(code).expect("invariante: código de prueba")
    }

    fn port(code: &str) -> syn::ItemTrait {
        syn::parse_str(code).expect("invariante: trait de prueba")
    }

    #[test]
    fn a_port_name_becomes_its_battery_name() {
        assert_eq!(snake_case("CommunityRepository"), "community_repository");
        assert_eq!(snake_case("SMSGateway"), "sms_gateway");
    }

    #[test]
    fn only_the_exact_macro_definition_counts() {
        let longer = file("// macro_rules! x_contract\nmacro_rules! x_contract_v2 { () => {} }");
        assert!(!defines_macro(&longer, "x_contract"));
        let exact = file("macro_rules! x_contract { () => {} }");
        assert!(defines_macro(&exact, "x_contract"));
    }

    #[test]
    fn invocations_ignore_comments_and_longer_names() {
        let f = file("// x_contract!\nlegacy_x_contract! {}\nmod t { crate::y_contract! {} }");
        let calls = invoked_macros(&f);
        assert!(!calls.contains("x_contract"));
        assert!(calls.contains("y_contract"));
    }

    #[test]
    fn an_aliased_port_is_resolved() {
        let f = file("use a::ModerationGateway as Moderation; impl Moderation for FakeX {}");
        assert_eq!(
            trait_impls(&f),
            [("ModerationGateway".to_string(), "FakeX".to_string())]
        );
    }

    #[test]
    fn a_generic_delegation_is_not_an_adapter() {
        let f = file("impl<T: P + ?Sized> P for std::sync::Arc<T> {}");
        assert!(trait_impls(&f).is_empty());
    }

    #[test]
    fn an_impl_inside_a_function_is_found() {
        let f = file(
            "#[test] fn t() { struct FakeX; impl P for FakeX {} impl FakeX { fn failing() {} } }",
        );
        assert_eq!(trait_impls(&f), [("P".to_string(), "FakeX".to_string())]);
        assert_eq!(
            inherent_fns(&f),
            [("FakeX".to_string(), "failing".to_string())]
        );
    }

    #[test]
    fn a_port_that_cannot_fail_needs_no_failing_double() {
        assert!(!is_fallible(&port(
            "pub trait P { fn f(&self) -> BoxFuture<'_, u8>; }"
        )));
        assert!(is_fallible(&port(
            "pub trait P { fn f(&self) -> BoxFuture<'_, Result<u8, Fault>>; }"
        )));
    }
}

/// Violaciones de la feature `testing` en el workspace de `root` (la raíz y
/// cada miembro), y cuántas activaciones de `testing` revisó. Solo cuenta la
/// `testing` de un crate del workspace: la de un crate externo no es la del
/// harness.
fn testing_feature_violations(root: &Path) -> (Vec<String>, usize) {
    fn activates_testing(value: &toml::Value) -> bool {
        value
            .get("features")
            .and_then(|f| f.as_array())
            .is_some_and(|f| f.iter().any(|f| f.as_str() == Some("testing")))
    }
    let members = workspace_members_at(root);
    let workspace = common::workspace_dependencies_at(root);
    let internal: BTreeSet<String> = members
        .iter()
        .filter_map(|(_, m)| m.get("package")?.get("name")?.as_str().map(str::to_string))
        .collect();
    let mut violations = Vec::new();
    let mut activations = 0;

    // La raíz: lo que declara `[workspace.dependencies]` lo hereda cada miembro,
    // en cualquier sección.
    let root_file = relative(&root.join("Cargo.toml"));
    for (key, value) in &workspace {
        let package = value.get("package").and_then(|p| p.as_str()).unwrap_or(key);
        if activates_testing(value) && internal.contains(package) {
            activations += 1;
            violations.push(format!(
                "{root_file}: `{key}` activa la feature `testing` en [workspace.dependencies]: \
                 la hereda cada miembro, también en [dependencies]; va en el \
                 [dev-dependencies] del miembro"
            ));
        }
    }

    for (dir, manifest) in &members {
        let file = relative(&dir.join("Cargo.toml"));
        // Clave del manifiesto → paquete real (renombres y herencia).
        let declared: Vec<(String, String, toml::Value)> = declared_dependencies(manifest);
        let packages = common::dependency_names(manifest, &workspace);
        let mut package_of: BTreeMap<String, String> = BTreeMap::new();
        for ((section, key, value), package) in declared.into_iter().zip(packages) {
            package_of.insert(key.clone(), package.clone());
            if !activates_testing(&value) || !internal.contains(&package) {
                continue;
            }
            activations += 1;
            if !section.ends_with("dev-dependencies") {
                violations.push(format!(
                    "{file}: `{key}` activa la feature `testing` en [{section}]: va en \
                     [dev-dependencies]"
                ));
            }
        }
        let features = manifest.get("features").and_then(|f| f.as_table());
        for (name, enabled) in features.into_iter().flatten() {
            let enabled = enabled.as_array().into_iter().flatten();
            for entry in enabled.filter_map(|e| e.as_str()) {
                // `testing` (la propia) o `dep/testing`, `dep?/testing`.
                let ours = match entry.split_once('/') {
                    None => entry == "testing",
                    Some((dep, feature)) => {
                        feature == "testing"
                            && package_of
                                .get(dep.trim_end_matches('?'))
                                .is_some_and(|p| internal.contains(p))
                    }
                };
                if !ours {
                    continue;
                }
                activations += 1;
                if name != "testing" {
                    violations.push(format!(
                        "{file}: la feature `{name}` activa `{entry}`: solo la feature \
                         `testing` la reenvía"
                    ));
                }
            }
        }
    }
    (violations, activations)
}

/// TDD-2: la feature `testing` (dobles y baterías de contrato, con `expect` y
/// métodos `pub` de prueba) solo se activa para los tests: en
/// `[dev-dependencies]`, o reenviada por la feature `testing` de otro crate.
/// En `[dependencies]` o desde otra feature (`default`), llegaría a producción.
#[test]
fn tdd_2_testing_feature_only_in_dev_dependencies() {
    let (violations, activations) = testing_feature_violations(&common::root());

    assert_no_violations(
        "tdd_2_testing_feature_only_in_dev_dependencies",
        "TDD-2: la feature `testing` se activa solo en [dev-dependencies] (o desde la \
         feature `testing`)",
        &[("activaciones de la feature `testing`", activations)],
        violations,
    );
}

#[test]
fn tdd_2_testing_feature_is_checked_in_layered_contexts() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/layered");

    let (violations, activations) = testing_feature_violations(&fixture);

    // Violación: la raíz, iam-api en [dependencies] e iam-application en
    // `default`. Cuentan pero no son violación: el de [dev-dependencies] de
    // iam-infrastructure y el reenvío de billing-api. No se cuentan: la feature
    // `testing` de un crate externo (`proptest`), en [dependencies] o reenviada.
    assert_eq!(activations, 5, "{violations:#?}");
    let base = "tools/architecture/tests/fixtures/layered";
    assert_eq!(
        violations,
        [
            format!(
                "{base}/Cargo.toml: `billing-application` activa la feature `testing` en \
                 [workspace.dependencies]: la hereda cada miembro, también en [dependencies]; \
                 va en el [dev-dependencies] del miembro"
            ),
            format!(
                "{base}/contexts/iam/api/Cargo.toml: `iam-application` activa la feature \
                 `testing` en [dependencies]: va en [dev-dependencies]"
            ),
            format!(
                "{base}/contexts/iam/application/Cargo.toml: la feature `default` activa \
                 `testing`: solo la feature `testing` la reenvía"
            ),
        ]
    );
}

/// Violaciones de `mod testing` sin el `cfg` de los tests en los crates de
/// `all`, y cuántos `mod testing` revisó.
fn testing_module_violations(all: &[Crate]) -> (Vec<String>, usize) {
    /// `cfg` admitidos, sin espacios.
    const GATES: &[&str] = &[
        "test",
        "feature=\"testing\"",
        "any(test,feature=\"testing\")",
        "any(feature=\"testing\",test)",
    ];
    fn gated(attrs: &[syn::Attribute]) -> bool {
        attrs.iter().any(|a| match &a.meta {
            syn::Meta::List(list) if list.path.is_ident("cfg") => {
                let predicate: String = list.tokens.to_string().split_whitespace().collect();
                GATES.contains(&predicate.as_str())
            }
            _ => false,
        })
    }
    /// `mod testing` de `items` y de sus módulos en línea, salvo los que tienen
    /// el `cfg` de los tests (ya lo cubre el del padre): `(línea, con el cfg de
    /// los tests)`. Un `mod x;` de archivo no se sigue: su `testing` se revisa
    /// en su archivo, sin el `cfg` del padre.
    fn modules(items: &[syn::Item], found: &mut Vec<(usize, bool)>) {
        for item in items {
            let syn::Item::Mod(m) = item else {
                continue;
            };
            if m.ident == "testing" {
                found.push((m.mod_token.span.start().line, gated(&m.attrs)));
            } else if !gated(&m.attrs)
                && let Some((_, inner)) = &m.content
            {
                modules(inner, found);
            }
        }
    }

    let mut violations = Vec::new();
    let mut count = 0;
    for krate in all {
        for path in krate.files("src") {
            let mut found = Vec::new();
            modules(&parse(&path).items, &mut found);
            count += found.len();
            for (line, _) in found.into_iter().filter(|(_, ok)| !ok) {
                violations.push(format!(
                    "{}:{line}: `mod testing` sin `#[cfg(test)]`, `#[cfg(feature = \"testing\")]` \
                     ni `#[cfg(any(test, feature = \"testing\"))]`: sus dobles y baterías \
                     llegarían a producción",
                    relative(&path)
                ));
            }
        }
    }
    (violations, count)
}

/// TDD-2: cada `mod testing` se compila solo para los tests: `#[cfg(test)]`,
/// `#[cfg(feature = "testing")]` o `#[cfg(any(test, feature = "testing"))]`.
/// Sin ese `cfg`, los dobles y baterías llegan a producción aunque la feature
/// se active bien.
#[test]
fn tdd_2_testing_modules_are_gated() {
    let (violations, modules) = testing_module_violations(&crates());

    assert_no_violations(
        "tdd_2_testing_modules_are_gated",
        "TDD-2: cada `mod testing` lleva `#[cfg(test)]`, `#[cfg(feature = \"testing\")]` o \
         `#[cfg(any(test, feature = \"testing\"))]`",
        &[("módulos `testing`", modules)],
        violations,
    );
}

#[test]
fn tdd_2_testing_modules_are_checked_in_layered_contexts() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/layered");

    let (violations, modules) = testing_module_violations(&crates_at(&fixture));

    // Violación: sin `cfg` (billing-application), con otro `cfg` (iam-domain)
    // y dentro de un módulo en línea sin `cfg` o con uno que no es el de los
    // tests (kernel). Cuentan pero no son violación: iam-application (`any(test,
    // feature)`) e iam-api (`test`). No se revisa: el de dentro de un módulo con
    // `cfg(test)`.
    assert_eq!(modules, 6, "{violations:#?}");
    let shown: Vec<&str> = violations
        .iter()
        .map(|v| v.rsplit("fixtures/layered/").next().unwrap_or(v))
        .collect();
    let rule = "`mod testing` sin `#[cfg(test)]`, `#[cfg(feature = \"testing\")]` ni \
                `#[cfg(any(test, feature = \"testing\"))]`: sus dobles y baterías llegarían a \
                producción";
    assert_eq!(
        shown,
        [
            format!("kernel/src/lib.rs:22: {rule}"),
            format!("kernel/src/lib.rs:29: {rule}"),
            format!("contexts/billing/application/src/lib.rs:35: {rule}"),
            format!("contexts/iam/domain/src/lib.rs:14: {rule}"),
        ],
        "{violations:#?}"
    );
}

/// Nombres de los `#[test]` (o `#[tokio::test]`) en los tokens, también los
/// que genera una macro: el primer `fn` después del atributo.
fn test_fn_names(tokens: proc_macro2::TokenStream, found: &mut Vec<String>) {
    let tokens: Vec<proc_macro2::TokenTree> = tokens.into_iter().collect();
    let mut pending_test = false;
    let mut after_fn = false;
    for (i, token) in tokens.iter().enumerate() {
        match token {
            proc_macro2::TokenTree::Punct(p) if p.as_char() == '#' => {
                if let Some(proc_macro2::TokenTree::Group(g)) = tokens.get(i + 1) {
                    let attr = g.stream().to_string().replace(' ', "");
                    if attr == "test" || attr.ends_with("::test") {
                        pending_test = true;
                    }
                }
            }
            proc_macro2::TokenTree::Ident(ident) => {
                if after_fn && pending_test {
                    found.push(ident.to_string());
                    pending_test = false;
                }
                after_fn = ident == "fn";
            }
            proc_macro2::TokenTree::Group(group) => {
                if group.delimiter() != proc_macro2::Delimiter::Bracket {
                    test_fn_names(group.stream(), found);
                }
                after_fn = false;
            }
            _ => after_fn = false,
        }
    }
}

/// Casos de unicidad que faltan en la batería de cada puerto con `insert`. Una
/// batería que falta la reporta `tdd_2_outbound_ports_have_a_contract_battery`.
fn uniqueness_case_violations(all: &[Crate]) -> (Vec<String>, usize) {
    let mut violations = Vec::new();
    let mut count = 0;
    for (name, declared) in &outbound_ports(all) {
        for port in declared.iter().filter(|p| p.inserts) {
            count += 1;
            let battery = port
                .contracts
                .as_ref()
                .map(|d| d.join(format!("{}.rs", snake_case(name))))
                .filter(|b| b.is_file());
            let Some(battery) = battery else {
                continue;
            };
            // Los casos son los `pub fn` de primer nivel (`pub async fn caso`) y
            // los `#[test]` que genera la macro (el concurrente puede vivir solo
            // en ella). Un helper privado no es un caso.
            let syntax = parse(&battery);
            let mut cases: Vec<String> = syntax
                .items
                .iter()
                .filter_map(|item| match item {
                    syn::Item::Fn(f) if matches!(f.vis, syn::Visibility::Public(_)) => {
                        Some(f.sig.ident.to_string())
                    }
                    _ => None,
                })
                .collect();
            let text = std::fs::read_to_string(&battery).expect("invariante: batería legible");
            let tokens: proc_macro2::TokenStream =
                text.parse().expect("invariante: tokens válidos");
            test_fn_names(tokens, &mut cases);
            let has = |words: &[&str]| cases.iter().any(|c| words.iter().any(|w| c.contains(w)));
            for (words, what) in [
                (
                    &["taken", "already_exists", "duplicate"][..],
                    "un caso de alta duplicada \
                  (`taken`, `already_exists` o `duplicate` en el nombre)",
                ),
                (
                    &["concurrent"][..],
                    "un caso de altas concurrentes (`concurrent` en el nombre)",
                ),
            ] {
                if !has(words) {
                    violations.push(format!(
                        "{}: `{name}` tiene `insert` y su batería no tiene {what}",
                        relative(&port.file)
                    ));
                }
            }
        }
    }
    violations.sort();
    (violations, count)
}

/// PER-3: la batería de un puerto con `insert` tiene un caso de alta duplicada
/// (su nombre dice `taken`, `already_exists` o `duplicate`) y uno de altas
/// concurrentes (`concurrent`): la unicidad la garantiza el almacén, y solo
/// esos casos lo comprueban en cada adaptador.
#[test]
fn per_3_insert_batteries_cover_duplicates_and_concurrency() {
    let (violations, count) = uniqueness_case_violations(&crates());

    assert_no_violations(
        "per_3_insert_batteries_cover_duplicates_and_concurrency",
        "PER-3: la batería de un puerto con `insert` tiene un caso de alta duplicada y uno de \
         altas concurrentes",
        &[("puertos salientes con insert", count)],
        violations,
    );
}

#[test]
fn per_3_uniqueness_cases_are_checked_in_the_persistence_fixture() {
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/persistence");

    let (violations, count) = uniqueness_case_violations(&common::crates_at(&fixture));

    assert_eq!(count, 2, "{violations:#?}");
    assert_eq!(
        violations,
        [
            "tools/architecture/tests/fixtures/persistence/contexts/billing/application/src/ports/\
          outbound/invoice_repository.rs: `InvoiceRepository` tiene `insert` y su batería no tiene \
          un caso de altas concurrentes (`concurrent` en el nombre)"
        ]
    );
}
