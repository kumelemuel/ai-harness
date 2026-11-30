//! Forma de los puertos async (RS-3).
//!
//! Cada método de un trait de `application/ports/{inbound,outbound}` devuelve
//! `BoxFuture`. Si toma argumentos prestados, declara un único lifetime y lo usa
//! en `&'a self`, en cada `&'a T` y en `BoxFuture<'a, …>`: así el future toma
//! prestado todo sin clonar, y no hay lifetimes que el compilador aceptaría
//! distintos. Con argumentos por valor, `&self` y `BoxFuture<'_, …>`.
//! Las capacidades del kernel (`Clock`, `IdGenerator`, `FaultReporter`) no viven
//! en `ports/` y son síncronas: no se recorren.

mod common;

use common::{Layer, assert_no_violations, crates, parse, relative, rust_files};

/// Por qué la firma de un método de puerto no tiene la forma de RS-3, o `None`.
fn shape_violation(sig: &syn::Signature) -> Option<String> {
    if sig.asyncness.is_some() {
        return Some(
            "`async fn`: devolver `BoxFuture` (un trait con `async fn` no es dyn-compatible)"
                .into(),
        );
    }
    let Some(future) = future_lifetime(&sig.output) else {
        return Some("no devuelve `BoxFuture<'_, …>`".into());
    };
    let Some(receiver) = sig.receiver() else {
        return Some("sin `&self`: un puerto es un objeto (`Arc<dyn …>`)".into());
    };
    if receiver.colon_token.is_some() {
        return Some("`self: &…`: usar la forma abreviada `&self` o `&'a self`".into());
    }
    if receiver.mutability.is_some() {
        return Some("`&mut self`: un puerto se usa como `&self`, a través de `Arc<dyn …>`".into());
    }
    let own = receiver
        .reference
        .as_ref()
        .map(|(_, lifetime)| lifetime.as_ref().map(|l| l.ident.to_string()));
    let Some(own) = own else {
        return Some("`self` por valor: un puerto se usa como `&self`".into());
    };
    let declared: Vec<String> = sig
        .generics
        .lifetimes()
        .map(|l| l.lifetime.ident.to_string())
        .collect();
    let mut borrowed = References::default();
    for input in &sig.inputs {
        if let syn::FnArg::Typed(arg) = input {
            syn::visit::visit_type(&mut borrowed, &arg.ty);
        }
    }
    if borrowed.impl_trait {
        return Some(
            "argumento `impl Trait`: el trait deja de ser dyn-compatible; usar `&'a dyn Trait`"
                .into(),
        );
    }
    if borrowed.lifetimes.is_empty() {
        // Por valor: `&self` con `'_`, o `&'a self` con `'a`.
        return match (own.as_deref(), future.as_str()) {
            (None, "_") => None,
            (Some(a), f) if a == f && declared == [a] => None,
            _ => Some(format!(
                "el future (`'{future}`) no toma el lifetime de `self`: `&self` y \
                 `BoxFuture<'_, …>`"
            )),
        };
    }
    let [single] = declared.as_slice() else {
        return Some(format!(
            "con argumentos prestados declara un único lifetime (`<'a>`), no {}",
            declared.len()
        ));
    };
    let mut wrong = Vec::new();
    if own.as_deref() != Some(single.as_str()) {
        wrong.push("`self`".to_string());
    }
    if borrowed
        .lifetimes
        .iter()
        .any(|l| l.as_deref() != Some(single.as_str()))
    {
        wrong.push("un argumento prestado".to_string());
    }
    if future != *single {
        wrong.push("el `BoxFuture`".to_string());
    }
    (!wrong.is_empty()).then(|| {
        format!(
            "{} no usa `'{single}`: `&'{single} self`, cada `&'{single} T` y `BoxFuture<'{single}, …>`",
            wrong.join(", ")
        )
    })
}

/// Lifetime del `BoxFuture` que devuelve la firma (`"_"`, `"a"`), o `None` si
/// no devuelve un `BoxFuture` con lifetime.
fn future_lifetime(output: &syn::ReturnType) -> Option<String> {
    let syn::ReturnType::Type(_, ty) = output else {
        return None;
    };
    let syn::Type::Path(path) = ty.as_ref() else {
        return None;
    };
    let last = path.path.segments.last()?;
    if last.ident != "BoxFuture" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    args.args.iter().find_map(|a| match a {
        syn::GenericArgument::Lifetime(l) => Some(l.ident.to_string()),
        _ => None,
    })
}

/// Lifetimes prestados de un tipo: los de sus referencias y los de sus rutas
/// (`Foo<'a>`), `None` si están elididos. `'static` no presta nada. No entra en
/// los `for<…>` ni en `Fn(…)`: sus lifetimes no son de la firma.
#[derive(Default)]
struct References {
    lifetimes: Vec<Option<String>>,
    impl_trait: bool,
}

impl References {
    fn push(&mut self, lifetime: Option<&syn::Lifetime>) {
        match lifetime.map(|l| l.ident.to_string()) {
            Some(name) if name == "static" => {}
            Some(name) if name == "_" => self.lifetimes.push(None),
            other => self.lifetimes.push(other),
        }
    }
}

impl<'ast> syn::visit::Visit<'ast> for References {
    fn visit_type_reference(&mut self, node: &'ast syn::TypeReference) {
        self.push(node.lifetime.as_ref());
        syn::visit::visit_type(self, &node.elem);
    }
    fn visit_generic_argument(&mut self, node: &'ast syn::GenericArgument) {
        match node {
            syn::GenericArgument::Lifetime(l) => self.push(Some(l)),
            _ => syn::visit::visit_generic_argument(self, node),
        }
    }
    fn visit_type_impl_trait(&mut self, _: &'ast syn::TypeImplTrait) {
        self.impl_trait = true;
    }
    fn visit_type_bare_fn(&mut self, _: &'ast syn::TypeBareFn) {}
    fn visit_parenthesized_generic_arguments(
        &mut self,
        _: &'ast syn::ParenthesizedGenericArguments,
    ) {
    }
    fn visit_bound_lifetimes(&mut self, _: &'ast syn::BoundLifetimes) {}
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

#[test]
fn rs_3_ports_return_box_future_with_a_single_lifetime() {
    let mut violations = Vec::new();
    let mut methods = 0;
    for krate in crates()
        .into_iter()
        .filter(|c| c.layer == Layer::Application)
    {
        for sub in ["src/ports/inbound", "src/ports/outbound"] {
            let Some(dir) = krate.path(sub).filter(|d| d.exists()) else {
                continue;
            };
            for file in rust_files(&dir) {
                let syntax = parse(&file);
                for t in traits_of(&syntax.items) {
                    for f in t.items.iter().filter_map(|i| match i {
                        syn::TraitItem::Fn(f) => Some(f),
                        _ => None,
                    }) {
                        methods += 1;
                        if let Some(why) = shape_violation(&f.sig) {
                            violations.push(format!(
                                "{}: `{}::{}` — {why}",
                                relative(&file),
                                t.ident,
                                f.sig.ident
                            ));
                        }
                    }
                }
            }
        }
    }
    assert_no_violations(
        "rs_3_ports_return_box_future_with_a_single_lifetime",
        "RS-3: un método de puerto devuelve `BoxFuture`; con argumentos prestados, un único \
         lifetime en `&'a self`, en cada `&'a T` y en `BoxFuture<'a, …>`",
        &[("métodos de traits de ports/", methods)],
        violations,
    );
}

mod shapes {
    use super::*;

    fn check(code: &str) -> Option<String> {
        let f: syn::TraitItemFn = syn::parse_str(code).expect("invariante: firma de prueba");
        shape_violation(&f.sig)
    }

    #[test]
    fn a_trait_in_an_inline_module_is_found() {
        let file: syn::File = syn::parse_str(
            "mod x { pub trait P { fn f(&self); } } #[cfg(test)] mod tests { trait Q {} }",
        )
        .expect("invariante: archivo de prueba");
        let names: Vec<String> = traits_of(&file.items)
            .iter()
            .map(|t| t.ident.to_string())
            .collect();
        assert_eq!(names, ["P"]);
    }

    #[test]
    fn borrowed_arguments_with_one_lifetime_pass() {
        assert_eq!(
            check("fn save<'a>(&'a self, c: &'a Community) -> BoxFuture<'a, Result<(), Fault>>;"),
            None
        );
        assert_eq!(
            check(
                "fn find<'a>(&'a self, s: &'a CommunitySlug, n: &'a [u8]) -> BoxFuture<'a, Result<Option<Community>, Fault>>;"
            ),
            None
        );
    }

    #[test]
    fn owned_arguments_with_an_elided_lifetime_pass() {
        assert_eq!(
            check(
                "fn execute(&self, c: CreateCommunityCommand) -> BoxFuture<'_, Result<R, Failure<E>>>;"
            ),
            None
        );
        assert_eq!(
            check(
                "fn execute<'a>(&'a self, c: Command) -> kernel::BoxFuture<'a, Result<R, Fault>>;"
            ),
            None
        );
    }

    #[test]
    fn a_synchronous_return_is_a_violation() {
        assert!(check("fn save(&self, c: &Community) -> Result<(), Fault>;").is_some());
        assert!(check("fn save(&self);").is_some());
    }

    #[test]
    fn an_async_fn_is_a_violation() {
        assert!(check("async fn save(&self, c: &Community) -> Result<(), Fault>;").is_some());
    }

    #[test]
    fn borrowed_arguments_with_elided_lifetimes_are_a_violation() {
        assert!(
            check("fn save(&self, c: &Community) -> BoxFuture<'_, Result<(), Fault>>;").is_some()
        );
    }

    #[test]
    fn two_lifetimes_are_a_violation() {
        assert!(
            check(
                "fn save<'a, 'b>(&'a self, c: &'b Community) -> BoxFuture<'a, Result<(), Fault>>;"
            )
            .is_some()
        );
        assert!(
            check(
                "fn save<'a, 'b>(&'a self, c: &'a Community) -> BoxFuture<'b, Result<(), Fault>>;"
            )
            .is_some()
        );
    }

    #[test]
    fn a_static_reference_is_not_borrowed() {
        assert_eq!(
            check("fn x(&self, c: &'static str) -> BoxFuture<'_, Result<(), Fault>>;"),
            None
        );
        assert_eq!(
            check(
                "fn x<'a>(&'a self, c: &'a T, k: &'static str) -> BoxFuture<'a, Result<(), Fault>>;"
            ),
            None
        );
    }

    #[test]
    fn a_higher_ranked_bound_is_not_a_second_lifetime() {
        assert_eq!(
            check(
                "fn x<'a>(&'a self, f: &'a dyn for<'b> Fn(&'b T)) -> BoxFuture<'a, Result<(), Fault>>;"
            ),
            None
        );
    }

    #[test]
    fn an_impl_trait_argument_is_its_own_violation() {
        let why = check("fn x(&self, f: impl Fn(&T)) -> BoxFuture<'_, Result<(), Fault>>;");
        assert!(why.is_some_and(|w| w.contains("impl")));
    }

    #[test]
    fn a_mutable_self_is_a_violation() {
        assert!(check("fn x(&mut self) -> BoxFuture<'_, Result<(), Fault>>;").is_some());
    }

    #[test]
    fn a_typed_self_is_named_as_such() {
        let why = check("fn x<'a>(self: &'a Self, c: &'a T) -> BoxFuture<'a, Result<(), Fault>>;");
        assert!(why.is_some_and(|w| w.contains("self: &")));
    }

    #[test]
    fn a_lifetime_in_a_path_counts_as_borrowed() {
        assert!(check("fn x(&self, c: Foo<'_>) -> BoxFuture<'_, Result<(), Fault>>;").is_some());
        assert_eq!(
            check("fn x<'a>(&'a self, c: Foo<'a>) -> BoxFuture<'a, Result<(), Fault>>;"),
            None
        );
    }

    #[test]
    fn a_self_or_future_without_the_lifetime_is_a_violation() {
        assert!(
            check("fn save<'a>(&self, c: &'a Community) -> BoxFuture<'a, Result<(), Fault>>;")
                .is_some()
        );
        assert!(
            check(
                "fn save<'a>(&'a self, c: &'a Community) -> BoxFuture<'static, Result<(), Fault>>;"
            )
            .is_some()
        );
    }
}
