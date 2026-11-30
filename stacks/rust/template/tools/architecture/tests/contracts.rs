//! Baterías de contrato y dobles de los puertos salientes (TDD-2, VER-1).
//!
//! - Cada puerto de `application/ports/outbound` tiene su batería en
//!   `testing/contracts/{puerto}.rs`, con la macro `{puerto}_contract!`.
//! - Cada archivo que implementa un puerto saliente (adaptador real o doble)
//!   invoca esa macro: el mismo contrato para todos.
//! - Cada doble (`Fake`, `Fixed`, `Stub`, `Spy`) de un puerto saliente tiene
//!   `failing()`: todo puerto puede fallar con un `Fault` (árbol B), y el
//!   handler necesita un test para esa rama.

mod common;

use common::{Layer, assert_no_violations, crates, parse, relative, rust_files};
use std::collections::BTreeMap;
use std::path::PathBuf;

const DOUBLE_PREFIXES: &[&str] = &["Fake", "Fixed", "Stub", "Spy"];

/// `CommunityRepository` → `community_repository`.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Puertos salientes: nombre → (archivo que lo declara, directorio de sus
/// baterías).
fn outbound_ports() -> BTreeMap<String, (PathBuf, Option<PathBuf>)> {
    let mut ports = BTreeMap::new();
    for app in crates()
        .into_iter()
        .filter(|c| c.layer == Layer::Application)
    {
        let Some(dir) = app.path("src/ports/outbound").filter(|d| d.exists()) else {
            continue;
        };
        let contracts = app.path("src/testing/contracts");
        for file in rust_files(&dir) {
            if file.components().any(|c| c.as_os_str() == "dtos") || file.ends_with("dtos.rs") {
                continue;
            }
            for item in parse(&file).items {
                if let syn::Item::Trait(t) = item {
                    ports.insert(t.ident.to_string(), (file.clone(), contracts.clone()));
                }
            }
        }
    }
    ports
}

/// Todos los archivos `.rs` del workspace que pueden implementar un puerto:
/// `src/` y `tests/` de todas las capas.
fn all_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = crates()
        .into_iter()
        .flat_map(|c| {
            let mut f = c.files("src");
            f.extend(c.files("tests"));
            f
        })
        .collect();
    files.sort();
    files.dedup();
    files
}

fn last_segment(path: &syn::Path) -> String {
    path.segments
        .last()
        .map(|s| s.ident.to_string())
        .unwrap_or_default()
}

fn self_name(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(p) => Some(last_segment(&p.path)),
        _ => None,
    }
}

#[test]
fn tdd_2_outbound_ports_have_a_contract_battery() {
    let mut violations = Vec::new();
    let ports = outbound_ports();
    for (port, (file, contracts)) in &ports {
        let name = snake(port);
        let battery = contracts.as_ref().map(|d| d.join(format!("{name}.rs")));
        let has_macro = battery.as_ref().is_some_and(|b| {
            b.exists()
                && std::fs::read_to_string(b)
                    .expect("invariante: archivo legible")
                    .contains(&format!("macro_rules! {name}_contract"))
        });
        if !has_macro {
            violations.push(format!(
                "{}: `{port}` — sin batería: `testing/contracts/{name}.rs` con \
                 `macro_rules! {name}_contract`",
                relative(file)
            ));
        }
    }
    assert_no_violations(
        "tdd_2_outbound_ports_have_a_contract_battery",
        "TDD-2: cada puerto saliente tiene su batería de contrato en \
         `testing/contracts/{puerto}.rs`",
        &[("puertos de ports/outbound", ports.len())],
        violations,
    );
}

#[test]
fn tdd_2_port_implementations_run_the_contract_battery() {
    let ports = outbound_ports();
    let mut violations = Vec::new();
    let mut implementations = 0;
    for file in all_files() {
        let text = std::fs::read_to_string(&file).expect("invariante: archivo legible");
        let syntax = parse(&file);
        let mut seen = Vec::new();
        collect_impls(&syntax.items, &mut seen);
        for (port, ty) in seen {
            if !ports.contains_key(&port) {
                continue;
            }
            implementations += 1;
            let invocation = format!("{}_contract!", snake(&port));
            if !text.contains(&invocation) {
                violations.push(format!(
                    "{}: `{ty}` implementa `{port}` sin correr su batería \
                     (`{invocation}` en el mismo archivo)",
                    relative(&file)
                ));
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
    let ports = outbound_ports();
    let mut violations = Vec::new();
    let mut doubles = 0;
    for file in all_files() {
        let syntax = parse(&file);
        let mut seen = Vec::new();
        collect_impls(&syntax.items, &mut seen);
        let mut inherent = Vec::new();
        collect_inherent_fns(&syntax.items, &mut inherent);
        for (port, ty) in seen {
            if !ports.contains_key(&port) || !DOUBLE_PREFIXES.iter().any(|p| ty.starts_with(p)) {
                continue;
            }
            doubles += 1;
            if !inherent.iter().any(|(t, f)| *t == ty && f == "failing") {
                violations.push(format!(
                    "{}: `{ty}` (doble de `{port}`) sin `failing()`: el handler necesita \
                     un `Fault` de este puerto para probar su rama del árbol B",
                    relative(&file)
                ));
            }
        }
    }
    assert_no_violations(
        "tdd_2_outbound_doubles_can_fail",
        "TDD-2: cada doble de un puerto saliente tiene `failing()`",
        &[("dobles de puertos salientes", doubles)],
        violations,
    );
}

/// `(puerto, tipo)` de cada `impl Puerto for Tipo`, también en módulos en línea.
fn collect_impls(items: &[syn::Item], out: &mut Vec<(String, String)>) {
    for item in items {
        match item {
            syn::Item::Impl(i) => {
                if let (Some((_, path, _)), Some(ty)) = (&i.trait_, self_name(&i.self_ty)) {
                    out.push((last_segment(path), ty));
                }
            }
            syn::Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    collect_impls(inner, out);
                }
            }
            _ => {}
        }
    }
}

/// `(tipo, función)` de cada `impl Tipo { fn … }`, también en módulos en línea.
fn collect_inherent_fns(items: &[syn::Item], out: &mut Vec<(String, String)>) {
    for item in items {
        match item {
            syn::Item::Impl(i) if i.trait_.is_none() => {
                if let Some(ty) = self_name(&i.self_ty) {
                    for f in &i.items {
                        if let syn::ImplItem::Fn(f) = f {
                            out.push((ty.clone(), f.sig.ident.to_string()));
                        }
                    }
                }
            }
            syn::Item::Mod(m) => {
                if let Some((_, inner)) = &m.content {
                    collect_inherent_fns(inner, out);
                }
            }
            _ => {}
        }
    }
}

mod names {
    use super::snake;

    #[test]
    fn a_port_name_becomes_its_battery_name() {
        assert_eq!(snake("CommunityRepository"), "community_repository");
        assert_eq!(snake("ModerationGateway"), "moderation_gateway");
    }
}
