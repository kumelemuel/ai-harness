//! Contrato de `CommunityRepository`: el comportamiento del que dependen los
//! handlers. Lo pasan el fake y todos los adaptadores reales.
//!
//! El puerto no declara errores (ERR-3): cualquier falla es `Fault`, así que no
//! hay casos por variante ni parámetros de la fábrica para provocarlas. Las
//! respuestas de `insert` (`CommunityInsertion`) tienen un caso cada una, y la
//! unicidad, uno de altas concurrentes (PER-3).

use crate::ports::outbound::CommunityRepository;
use crate::ports::outbound::dtos::CommunityInsertion;
use communities_domain::Community;
use communities_domain::value_objects::{CommunityId, CommunityName, CommunitySlug, OwnerId};

fn slug(value: &str) -> CommunitySlug {
    CommunitySlug::new(value.into()).expect("invariante: slug de prueba válido")
}

/// Como lo guarda un handler: sin eventos pendientes, porque no se persisten.
/// Así `find` puede devolver un agregado igual al guardado en cualquier
/// adaptador, también en uno que reconstituye desde una base de datos.
fn community(id: &str, slug_value: &str) -> Community {
    let (community, _events) = Community::create(
        CommunityId::new(id.into()),
        OwnerId::new("alice".into()),
        slug(slug_value),
        CommunityName::new("Rust Chile".into()).expect("invariante: nombre de prueba válido"),
        true,
    )
    .take_events();
    community
}

async fn save(adapter: &impl CommunityRepository, community: &Community) {
    adapter
        .save(community)
        .await
        .expect("contrato: save no falla con el adaptador sano");
}

async fn insert(adapter: &impl CommunityRepository, community: &Community) -> CommunityInsertion {
    adapter
        .insert(community)
        .await
        .expect("contrato: insert no falla con el adaptador sano")
}

async fn find(adapter: &impl CommunityRepository, value: &str) -> Option<Community> {
    adapter
        .find_by_slug(&slug(value))
        .await
        .expect("contrato: find_by_slug no falla con el adaptador sano")
}

/// Lo que se guarda se encuentra por su slug, igual a como se guardó.
pub async fn finds_a_saved_community_by_slug<R: CommunityRepository>(new_adapter: impl Fn() -> R) {
    let adapter = new_adapter();
    let saved = community("c-1", "rust-chile");
    save(&adapter, &saved).await;

    assert_eq!(find(&adapter, "rust-chile").await, Some(saved));
}

/// "No existe" no es un error: `find_by_slug` devuelve `None` (ERR-1).
pub async fn unknown_slug_is_none_not_an_error<R: CommunityRepository>(
    new_adapter: impl Fn() -> R,
) {
    let adapter = new_adapter();

    assert_eq!(find(&adapter, "rust-chile").await, None);
}

/// El slug se compara entero: ni prefijo ni extensión de uno guardado.
pub async fn find_by_slug_matches_the_whole_slug<R: CommunityRepository>(
    new_adapter: impl Fn() -> R,
) {
    let adapter = new_adapter();
    save(&adapter, &community("c-1", "rust-chile")).await;

    assert_eq!(find(&adapter, "rust").await, None);
    assert_eq!(find(&adapter, "rust-chile-sur").await, None);
}

/// Con varias comunidades, cada slug encuentra la suya.
pub async fn finds_each_community_by_its_own_slug<R: CommunityRepository>(
    new_adapter: impl Fn() -> R,
) {
    let adapter = new_adapter();
    let chile = community("c-1", "rust-chile");
    let peru = community("c-2", "rust-peru");
    save(&adapter, &chile).await;
    save(&adapter, &peru).await;

    assert_eq!(find(&adapter, "rust-chile").await, Some(chile));
    assert_eq!(find(&adapter, "rust-peru").await, Some(peru));
}

/// Guardar un agregado con un id existente lo reemplaza: no lo duplica ni deja
/// visible el estado anterior.
pub async fn save_replaces_the_community_with_the_same_id<R: CommunityRepository>(
    new_adapter: impl Fn() -> R,
) {
    let adapter = new_adapter();
    save(&adapter, &community("c-1", "first")).await;
    let second = community("c-1", "second");
    save(&adapter, &second).await;

    assert_eq!(find(&adapter, "first").await, None);
    assert_eq!(find(&adapter, "second").await, Some(second));
}

/// Un alta con un slug libre guarda la comunidad, y se encuentra por su slug.
pub async fn inserts_a_community_with_a_free_slug<R: CommunityRepository>(
    new_adapter: impl Fn() -> R,
) {
    let adapter = new_adapter();
    let first = community("c-1", "rust-chile");

    assert_eq!(insert(&adapter, &first).await, CommunityInsertion::Inserted);
    assert_eq!(find(&adapter, "rust-chile").await, Some(first));
}

/// Un alta con un slug ocupado responde `SlugTaken` y no guarda nada: la
/// comunidad que ya tenía el slug sigue intacta.
pub async fn insert_with_a_taken_slug_is_slug_taken<R: CommunityRepository>(
    new_adapter: impl Fn() -> R,
) {
    let adapter = new_adapter();
    let first = community("c-1", "rust-chile");
    insert(&adapter, &first).await;

    let second = community("c-2", "rust-chile");

    assert_eq!(
        insert(&adapter, &second).await,
        CommunityInsertion::SlugTaken
    );
    assert_eq!(find(&adapter, "rust-chile").await, Some(first));
}

/// Cuántos hilos compiten por un mismo slug en el caso concurrente.
pub const CONTENDERS: usize = 8;

/// Un competidor del caso concurrente: un id propio, el mismo slug.
pub async fn contend_for_a_slug<R: CommunityRepository>(
    adapter: &R,
    contender: usize,
) -> CommunityInsertion {
    insert(adapter, &community(&format!("c-{contender}"), "rust-chile")).await
}

/// De los competidores, exactamente uno guarda; los demás ven `SlugTaken`.
pub fn one_contender_wins(outcomes: &[CommunityInsertion]) {
    let inserted = outcomes
        .iter()
        .filter(|o| **o == CommunityInsertion::Inserted)
        .count();
    assert_eq!(
        inserted, 1,
        "contrato: un solo alta gana el slug: {outcomes:?}"
    );
    assert_eq!(outcomes.len(), CONTENDERS);
}

/// Después de la competencia, el slug encuentra una comunidad.
pub async fn the_slug_belongs_to_one_community<R: CommunityRepository>(adapter: &R) {
    assert!(find(adapter, "rust-chile").await.is_some());
}

/// Genera un `#[test]` por caso del contrato de `CommunityRepository`.
///
/// - `new_adapter`: expresión que construye un adaptador nuevo y vacío. Se
///   evalúa en un módulo hijo del que invoca la macro (`use super::*`).
/// - `run`: cómo ejecutar cada future (`block_on`, o un runtime real). El caso
///   concurrente lo llama desde varios hilos a la vez: un adaptador con IO
///   real le pasa una función que entra a un runtime compartido.
///
/// Un caso nuevo se agrega aquí y como `async fn` arriba.
#[macro_export]
macro_rules! community_repository_contract {
    (new_adapter: $new_adapter:expr, run: $run:expr $(,)?) => {
        mod community_repository_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::community_repository as contract;

            #[test]
            fn finds_a_saved_community_by_slug() {
                ($run)(contract::finds_a_saved_community_by_slug(|| $new_adapter));
            }

            #[test]
            fn unknown_slug_is_none_not_an_error() {
                ($run)(contract::unknown_slug_is_none_not_an_error(|| $new_adapter));
            }

            #[test]
            fn find_by_slug_matches_the_whole_slug() {
                ($run)(contract::find_by_slug_matches_the_whole_slug(|| {
                    $new_adapter
                }));
            }

            #[test]
            fn finds_each_community_by_its_own_slug() {
                ($run)(contract::finds_each_community_by_its_own_slug(|| {
                    $new_adapter
                }));
            }

            #[test]
            fn inserts_a_community_with_a_free_slug() {
                ($run)(contract::inserts_a_community_with_a_free_slug(|| {
                    $new_adapter
                }));
            }

            #[test]
            fn insert_with_a_taken_slug_is_slug_taken() {
                ($run)(contract::insert_with_a_taken_slug_is_slug_taken(|| {
                    $new_adapter
                }));
            }

            /// PER-3: altas concurrentes del mismo slug, en hilos reales.
            #[test]
            fn concurrent_inserts_of_a_slug_keep_one() {
                let adapter = $new_adapter;
                let outcomes: Vec<_> = std::thread::scope(|scope| {
                    let contenders: Vec<_> = (0..contract::CONTENDERS)
                        .map(|contender| {
                            let adapter = &adapter;
                            scope.spawn(move || {
                                ($run)(contract::contend_for_a_slug(adapter, contender))
                            })
                        })
                        .collect();
                    contenders
                        .into_iter()
                        .map(|c| {
                            c.join()
                                .expect("contrato: un competidor no entra en pánico")
                        })
                        .collect()
                });
                contract::one_contender_wins(&outcomes);
                ($run)(contract::the_slug_belongs_to_one_community(&adapter));
            }

            #[test]
            fn save_replaces_the_community_with_the_same_id() {
                ($run)(contract::save_replaces_the_community_with_the_same_id(
                    || $new_adapter,
                ));
            }
        }
    };
}
