//! El núcleo no escribe en la salida (ERR-4).
//!
//! HEX-2 impide los crates de logging en `domain` y `application`; este test
//! cubre lo que el lenguaje trae sin dependencias: las macros de `std` que
//! escriben en stdout o stderr. El núcleo es el kernel, `domain` y
//! `application`. El árbol B se registra en el borde, a través de
//! `FaultReporter`: tampoco escriben la capa api ni `edge/*`
//! (`err_4_driving_adapters_do_not_write_to_output`). Escribe el adaptador del
//! reporter (`infrastructure/*`), y el composition root al arrancar.

mod common;

use common::{Crate, Layer, assert_no_violations, crates, crates_at, parse, relative};
use proc_macro2::{TokenStream, TokenTree};
use std::fs;
use std::path::{Path, PathBuf};
use syn::visit::Visit;

const OUTPUT_MACROS: &[&str] = &["println", "eprintln", "print", "eprint", "dbg"];

/// ¿El atributo es un `cfg` que exige `test`? `cfg(test)` y `cfg(all(…, test, …))`
/// sí; `cfg(any(test, feature = "testing"))` no, porque compila sin `test`.
fn requires_test(attr: &syn::Attribute) -> bool {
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
struct TestOnly<'a> {
    file: &'a Path,
    lines: Vec<(usize, usize)>,
    files: Vec<PathBuf>,
    /// Qué `cfg` marca código de test: `requires_test` (solo compila con
    /// `test`) o `mentions_test` (también los dobles de `feature = "testing"`).
    is_test: fn(&syn::Attribute) -> bool,
}

/// ¿El atributo es un `cfg` que menciona `test`, también dentro de `any`?
/// `cfg(any(test, feature = "testing"))` sí: son los dobles.
fn mentions_test(attr: &syn::Attribute) -> bool {
    fn has_test(tokens: TokenStream) -> bool {
        tokens.into_iter().any(|t| match t {
            TokenTree::Ident(i) => i == "test",
            TokenTree::Group(g) => has_test(g.stream()),
            _ => false,
        })
    }
    attr.path().is_ident("cfg")
        && attr
            .meta
            .require_list()
            .is_ok_and(|l| has_test(l.tokens.clone()))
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

impl<'ast> Visit<'ast> for TestOnly<'_> {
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

/// Invocaciones `nombre!` (también `std::println!`) en todos los tokens del
/// archivo, incluidos los argumentos de otras macros y los cuerpos de `macro_rules!`.
fn invocations(tokens: TokenStream, found: &mut Vec<(usize, String)>) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    for (i, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Group(group) => invocations(group.stream(), found),
            TokenTree::Ident(ident)
                if OUTPUT_MACROS.contains(&ident.to_string().as_str())
                    && matches!(tokens.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '!') =>
            {
                found.push((ident.span().start().line, format!("{ident}!")));
            }
            _ => {}
        }
    }
}

/// Invocaciones de salida (`println!`, `eprintln!`, `print!`, `eprint!`,
/// `dbg!`) en `src/` de los crates de `layers`, fuera de lo que compila solo
/// con `test`: `(archivo:línea, macro)` y los archivos revisados.
fn output_invocations(all: &[Crate], layers: &[Layer]) -> (Vec<(String, String)>, usize) {
    let mut found_all = Vec::new();
    let mut checked = 0;
    for krate in all.iter().filter(|c| layers.contains(&c.layer)) {
        let files = krate.files("src");
        let mut test_files: Vec<PathBuf> = Vec::new();
        let mut per_file = Vec::new();
        for file in &files {
            let syntax = parse(file);
            let mut test_only = TestOnly {
                file,
                lines: Vec::new(),
                files: Vec::new(),
                is_test: requires_test,
            };
            let whole_file = syntax.attrs.iter().any(requires_test); // `#![cfg(test)]`
            test_only.visit_file(&syntax);
            test_files.append(&mut test_only.files);
            per_file.push((file, whole_file, test_only.lines));
        }

        for (file, whole_file, lines) in per_file {
            if whole_file || test_files.iter().any(|t| file.starts_with(t)) {
                continue;
            }
            checked += 1;
            let text = fs::read_to_string(file).expect("invariante: archivo legible");
            let tokens: TokenStream = text.parse().expect("invariante: tokens válidos");
            let mut found = Vec::new();
            invocations(tokens, &mut found);
            for (line, name) in found {
                if !lines.iter().any(|(a, b)| (*a..=*b).contains(&line)) {
                    found_all.push((format!("{}:{line}", relative(file)), name));
                }
            }
        }
    }
    (found_all, checked)
}

/// El núcleo (ERR-4): el kernel también (HEX-8: solo `std`).
const CORE_LAYERS: &[Layer] = &[Layer::Kernel, Layer::Domain, Layer::Application];

#[test]
fn err_4_core_does_not_write_to_output() {
    let (found, checked) = output_invocations(&crates(), CORE_LAYERS);
    let violations = found
        .into_iter()
        .map(|(at, name)| {
            format!(
                "{at}: `{name}` — el núcleo no escribe en la salida; devolver el \
                 error (árbol A) o propagarlo como `Fault` (árbol B)"
            )
        })
        .collect();
    assert_no_violations(
        "err_4_core_does_not_write_to_output",
        "ERR-4: el kernel, `domain` y `application` no invocan `println!`, `eprintln!`, \
         `print!`, `eprint!` ni `dbg!` fuera de `#[cfg(test)]` (el registro ocurre en el borde)",
        &[(
            "archivos del kernel, domain y application que compilan sin test",
            checked,
        )],
        violations,
    );
}

/// Capas driving: el `fold` de `api` y el borde compartido traducen el árbol B
/// con `unexpected(&fault, reporter)`; el registro es del `FaultReporter`
/// (ERR-4), cuyo adaptador vive en `infrastructure/*`, fuera de estas capas.
const DRIVING_LAYERS: &[Layer] = &[Layer::Api, Layer::Edge];

#[test]
fn err_4_driving_adapters_do_not_write_to_output() {
    let (found, checked) = output_invocations(&crates(), DRIVING_LAYERS);
    let violations = found
        .into_iter()
        .map(|(at, name)| {
            format!(
                "{at}: `{name}` — la capa api y el borde no escriben en la salida; el árbol B \
                 se traduce con `unexpected(&fault, reporter)` y lo registra el `FaultReporter`"
            )
        })
        .collect();
    assert_no_violations(
        "err_4_driving_adapters_do_not_write_to_output",
        "ERR-4: `api` y `edge/*` no invocan `println!`, `eprintln!`, `print!`, `eprint!` ni \
         `dbg!` fuera de `#[cfg(test)]` (el registro es del `FaultReporter`)",
        &[("archivos de api y edge que compilan sin test", checked)],
        violations,
    );
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// `archivo:línea macro`, con la ruta relativa al fixture.
fn found_in(name: &str, layers: &[Layer]) -> Vec<String> {
    let (found, _) = output_invocations(&crates_at(&fixture(name)), layers);
    let prefix = format!("fixtures/{name}/");
    found
        .into_iter()
        .map(|(at, macro_name)| {
            let at = at.rsplit(prefix.as_str()).next().unwrap_or(&at).to_string();
            format!("{at} {macro_name}")
        })
        .collect()
}

#[test]
fn err_4_core_output_covers_the_kernel() {
    assert_eq!(
        found_in("layered", CORE_LAYERS),
        ["kernel/src/trace.rs:4 println!"]
    );
}

/// Por capa: `iam-api` escribe en la salida; `iam-infrastructure` no es
/// driving, y el `#[cfg(test)]` no cuenta.
#[test]
fn err_4_driving_output_is_checked_in_layered_contexts() {
    assert_eq!(
        found_in("layered", DRIVING_LAYERS),
        ["contexts/iam/api/src/unexpected.rs:6 eprintln!"]
    );
}

/// legacy: con `shared/` como kernel.
#[cfg(feature = "legacy")]
#[test]
fn err_4_core_output_covers_the_legacy_kernel() {
    assert_eq!(
        found_in("legacy", CORE_LAYERS),
        ["shared/src/trace.rs:4 println!"]
    );
}

#[cfg(feature = "legacy")]
#[test]
fn err_4_driving_output_is_checked_in_legacy_contexts() {
    // `infrastructure/trace.rs` (Infrastructure) y el `#[cfg(test)]` de
    // `unexpected.rs` no cuentan.
    assert_eq!(
        found_in("legacy", DRIVING_LAYERS),
        ["contexts/iam/src/infrastructure/http/unexpected.rs:6 eprintln!"]
    );
}

/// Prefijos admitidos en el mensaje de un `expect` de producción (RS-2):
/// `invariante:` nombra el invariante roto. `pendiente:` es la forma
/// transitoria de TDD-1 (una firma que pasa a ser falible falla fuerte hasta
/// que llega su propagación) y no sobrevive a la rebanada: lo ve el revisor.
const EXPECT_PREFIXES: &[&str] = &["invariante:", "pendiente:"];

/// `.expect(…)` de un archivo cuyo mensaje no es un literal con uno de los
/// prefijos: `(línea, mensaje o "no es un literal")`.
fn unnamed_expects(tokens: TokenStream, found: &mut Vec<(usize, String)>) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    for (i, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Ident(ident)
                if (ident == "expect" || ident == "expect_err")
                    && i > 0
                    && matches!(&tokens[i - 1], TokenTree::Punct(p) if p.as_char() == '.') =>
            {
                let Some(TokenTree::Group(args)) = tokens.get(i + 1) else {
                    continue;
                };
                let args: Vec<TokenTree> = args.stream().into_iter().collect();
                let line = ident.span().start().line;
                match args.as_slice() {
                    [TokenTree::Literal(lit)] => {
                        let text = lit.to_string();
                        // `"…"`, `r"…"` o `r#"…"#`: el valor, sin comillas ni escapes.
                        let named = syn::parse_str::<syn::LitStr>(&text).is_ok_and(|m| {
                            EXPECT_PREFIXES.iter().any(|p| m.value().starts_with(p))
                        });
                        if !named {
                            found.push((line, text));
                        }
                    }
                    _ => found.push((line, "no es un literal".into())),
                }
            }
            TokenTree::Group(group) => unnamed_expects(group.stream(), found),
            _ => {}
        }
    }
}

/// Hallazgos de `find` en `src/` de producción: el kernel, los contextos,
/// `edge/*`, la infraestructura compartida y `apps/*` (no `tools/*`), sin lo que
/// está bajo un `cfg` que menciona `test` (los tests y los dobles,
/// `#[cfg(any(test, feature = "testing"))] mod testing;`), por su atributo y no
/// por su nombre. Devuelve `(archivo, línea, hallazgo)` y los archivos revisados.
fn production_findings(
    find: fn(TokenStream, &mut Vec<(usize, String)>),
) -> (Vec<(String, usize, String)>, usize) {
    let mut findings = Vec::new();
    let mut checked = 0;
    for krate in crates() {
        let files = krate.files("src");
        let mut test_files: Vec<PathBuf> = Vec::new();
        let mut per_file = Vec::new();
        for file in &files {
            let syntax = parse(file);
            let mut test_only = TestOnly {
                file,
                lines: Vec::new(),
                files: Vec::new(),
                is_test: mentions_test,
            };
            let whole_file = syntax.attrs.iter().any(mentions_test);
            test_only.visit_file(&syntax);
            test_files.append(&mut test_only.files);
            per_file.push((file, whole_file, test_only.lines));
        }
        for (file, whole_file, lines) in per_file {
            if whole_file || test_files.iter().any(|t| file.starts_with(t)) {
                continue;
            }
            checked += 1;
            let text = fs::read_to_string(file).expect("invariante: archivo legible");
            let tokens: TokenStream = text.parse().expect("invariante: tokens válidos");
            let mut found = Vec::new();
            find(tokens, &mut found);
            for (line, message) in found {
                if !lines.iter().any(|(a, b)| (*a..=*b).contains(&line)) {
                    findings.push((relative(file), line, message));
                }
            }
        }
    }
    (findings, checked)
}

/// RS-2: un `expect` de producción nombra el invariante que se rompió
/// (`"invariante: …"`). Un método propio llamado `expect` también cuenta.
#[test]
fn rs_2_expect_names_the_invariant() {
    let (findings, checked) = production_findings(unnamed_expects);
    let violations = findings
        .into_iter()
        .map(|(file, line, message)| {
            format!(
                "{file}:{line}: `expect({message})` — el mensaje nombra el invariante: \
                 `expect(\"invariante: …\")`; una falla técnica es `Fault`, no un pánico"
            )
        })
        .collect();
    assert_no_violations(
        "rs_2_expect_names_the_invariant",
        "RS-2: cada `expect` de producción empieza con \"invariante:\" (o \"pendiente:\", \
         transitorio, TDD-1)",
        &[("archivos de producción", checked)],
        violations,
    );
}

/// RS-2: un `panic!` o `unreachable!` de producción nombra el invariante que se
/// rompió, como un `expect`. Sin mensaje, `unreachable!()` no dice por qué el
/// brazo no se alcanza; si se alcanza, es un caso que el tipo debería excluir.
#[test]
fn rs_2_panics_name_the_invariant() {
    let (findings, checked) = production_findings(unnamed_panics);
    let violations = findings
        .into_iter()
        .map(|(file, line, call)| {
            format!(
                "{file}:{line}: `{call}` — el mensaje nombra el invariante: \
                 `panic!(\"invariante: …\")`; una falla técnica es `Fault`, y un caso \
                 imposible se excluye con el tipo"
            )
        })
        .collect();
    assert_no_violations(
        "rs_2_panics_name_the_invariant",
        "RS-2: cada `panic!` y `unreachable!` de producción empieza con \"invariante:\" (o \
         \"pendiente:\", transitorio, TDD-1)",
        &[("archivos de producción", checked)],
        violations,
    );
}

mod expects {
    use super::*;

    fn found(code: &str) -> Vec<String> {
        let mut found = Vec::new();
        unnamed_expects(
            code.parse().expect("invariante: tokens de prueba"),
            &mut found,
        );
        found.into_iter().map(|(_, m)| m).collect()
    }

    #[test]
    fn a_named_invariant_passes() {
        assert_eq!(
            found(r#"fn f() { x.lock().expect("invariante: mutex sin envenenar"); }"#),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_pending_propagation_passes() {
        assert_eq!(
            found(r#"fn f() { port.save().expect("pendiente: propagar el Fault con su test"); }"#),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_message_without_the_prefix_is_found() {
        assert_eq!(
            found(r#"fn f() { x.lock().expect("mutex poisoned"); }"#),
            ["\"mutex poisoned\""]
        );
    }

    #[test]
    fn a_message_that_is_not_a_literal_is_found() {
        assert_eq!(
            found(r#"fn f() { x.expect(&format!("{y}")); }"#),
            ["no es un literal"]
        );
    }

    #[test]
    fn nested_calls_and_macros_are_found() {
        assert_eq!(
            found(r#"fn f() { g(a.expect("x")); m!(b.expect("y")); }"#),
            ["\"x\"", "\"y\""]
        );
    }

    #[test]
    fn a_raw_string_with_the_prefix_passes() {
        assert_eq!(
            found(r##"fn f() { a.expect(r"invariante: x"); b.expect(r#"invariante: "y""#); }"##),
            Vec::<String>::new()
        );
    }

    /// `expect_err` también entra en pánico.
    #[test]
    fn expect_err_is_checked_too() {
        assert_eq!(found(r#"fn f() { r.expect_err("boom"); }"#), ["\"boom\""]);
    }

    #[test]
    fn a_method_named_expect_without_a_dot_is_ignored() {
        assert_eq!(
            found(r#"fn expect(m: &str) {} fn f() { expect("x"); }"#),
            Vec::<String>::new()
        );
    }
}

/// Macros que entran en pánico y llevan mensaje (RS-2). `todo!` y
/// `unimplemented!` no están: son código sin terminar, y los prohíbe clippy
/// (`todo`, `unimplemented` en deny). `std::panic::panic_any` y los `assert*!`
/// con mensaje tampoco: los revisa el revisor.
const PANIC_MACROS: &[&str] = &["panic", "unreachable"];

/// `panic!`/`unreachable!` de un archivo cuyo mensaje no empieza con
/// `"invariante:"` ni con `"pendiente:"` (el brazo del `fold` de una variante
/// nueva en el commit del contrato, TDD-1; transitorio, como en `expect`): `(línea, macro y mensaje)`. Sin mensaje, o con uno que no
/// es un literal, también cuenta.
fn unnamed_panics(tokens: TokenStream, found: &mut Vec<(usize, String)>) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    for (i, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Ident(ident)
                if PANIC_MACROS.contains(&ident.to_string().as_str())
                    && matches!(tokens.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '!') =>
            {
                let Some(TokenTree::Group(args)) = tokens.get(i + 2) else {
                    continue;
                };
                let args: Vec<TokenTree> = args.stream().into_iter().collect();
                let message = match args.as_slice() {
                    [] => String::new(),
                    [TokenTree::Literal(lit), rest @ ..]
                        if rest.is_empty()
                            || matches!(&rest[0], TokenTree::Punct(p) if p.as_char() == ',') =>
                    {
                        let text = lit.to_string();
                        let named = syn::parse_str::<syn::LitStr>(&text).is_ok_and(|m| {
                            EXPECT_PREFIXES.iter().any(|p| m.value().starts_with(p))
                        });
                        if named {
                            continue;
                        }
                        text
                    }
                    _ => "no es un literal".into(),
                };
                found.push((ident.span().start().line, format!("{ident}!({message})")));
            }
            TokenTree::Group(group) => unnamed_panics(group.stream(), found),
            _ => {}
        }
    }
}

mod panics {
    use super::*;

    fn found(code: &str) -> Vec<String> {
        let mut found = Vec::new();
        unnamed_panics(
            code.parse().expect("invariante: tokens de prueba"),
            &mut found,
        );
        found.into_iter().map(|(_, m)| m).collect()
    }

    #[test]
    fn a_named_invariant_passes() {
        assert_eq!(
            found(
                r#"fn f() { panic!("invariante: {x} sin dueño"); unreachable!("invariante: y"); }"#
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_message_without_the_prefix_is_found() {
        assert_eq!(
            found(r#"fn f() { panic!("boom"); std::unreachable!("nunca"); }"#),
            ["panic!(\"boom\")", "unreachable!(\"nunca\")"]
        );
    }

    /// El brazo del `fold` de una variante nueva, en el commit del contrato
    /// (TDD-1): transitorio, como `expect("pendiente: …")`.
    #[test]
    fn a_pending_fold_arm_passes() {
        assert_eq!(
            found(r#"fn f() { unreachable!("pendiente: traducir la variante con su test"); }"#),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_panic_without_a_message_is_found() {
        assert_eq!(
            found(r#"fn f() { unreachable!(); panic!(); }"#),
            ["unreachable!()", "panic!()"]
        );
    }

    #[test]
    fn a_message_that_is_not_a_literal_is_found() {
        assert_eq!(
            found(r#"fn f() { panic!(m); }"#),
            ["panic!(no es un literal)"]
        );
    }

    #[test]
    fn panics_inside_other_macros_and_brackets_are_found() {
        assert_eq!(
            found(r#"fn f() { m!(panic!["x"]); match a { _ => unreachable!{"y"} } }"#),
            ["panic!(\"x\")", "unreachable!(\"y\")"]
        );
    }

    #[test]
    fn a_function_or_path_named_panic_is_ignored() {
        assert_eq!(
            found(r#"fn f() { panic("x"); std::panic::catch_unwind(g); }"#),
            Vec::<String>::new()
        );
    }
}
