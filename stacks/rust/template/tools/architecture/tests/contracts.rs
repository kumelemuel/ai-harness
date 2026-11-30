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

use common::{Crate, Layer, assert_no_violations, crates, parse, relative, rust_files, snake_case};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use syn::visit::Visit;

const DOUBLE_PREFIXES: &[&str] = &["Fake", "Fixed", "Stub", "Spy"];

struct Port {
    context: Option<String>,
    file: PathBuf,
    contracts: Option<PathBuf>,
    fallible: bool,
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
