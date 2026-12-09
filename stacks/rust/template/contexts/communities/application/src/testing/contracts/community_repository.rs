//! Contrato de `CommunityRepository`: el comportamiento del que dependen los
//! handlers. Lo pasan el fake y todos los adaptadores reales.
//!
//! El puerto no declara errores (ERR-3): cualquier falla es `Fault`, así que no
//! hay casos por variante ni parámetros de la fábrica para provocarlas. Las
//! respuestas de `insert` (`CommunityInsertion`) tienen un caso cada una, y la
//! unicidad, uno de altas concurrentes (PER-3). Toda comunidad entra por
//! `insert`; `save` solo actualiza.

use crate::ports::outbound::CommunityRepository;
use crate::ports::outbound::dtos::CommunityInsertion;
use communities_domain::Community;
use communities_domain::value_objects::{CommunityId, CommunityName, CommunitySlug, OwnerId};
use std::future::Future;

fn slug(value: &str) -> CommunitySlug {
    CommunitySlug::new(value.into()).expect("invariante: slug de prueba válido")
}

/// Como lo guarda un handler: sin eventos pendientes, porque no se persisten.
/// Así `find` puede devolver un agregado igual al guardado en cualquier
/// adaptador, también en uno que reconstituye desde una base de datos.
fn named(id: &str, slug_value: &str, name: &str) -> Community {
    let (community, _events) = Community::create(
        CommunityId::new(id.into()),
        OwnerId::new("alice".into()),
        slug(slug_value),
        CommunityName::new(name.into()).expect("invariante: nombre de prueba válido"),
        true,
    )
    .take_events();
    community
}

fn community(id: &str, slug_value: &str) -> Community {
    named(id, slug_value, "Rust Chile")
}

async fn insert(adapter: &impl CommunityRepository, community: &Community) -> CommunityInsertion {
    adapter
        .insert(community)
        .await
        .expect("contrato: insert no falla con el adaptador sano")
}

async fn save(adapter: &impl CommunityRepository, community: &Community) {
    adapter
        .save(community)
        .await
        .expect("contrato: save no falla con el adaptador sano");
}

async fn find(adapter: &impl CommunityRepository, value: &str) -> Option<Community> {
    adapter
        .find_by_slug(&slug(value))
        .await
        .expect("contrato: find_by_slug no falla con el adaptador sano")
}

/// Lo que se da de alta se encuentra por su slug, igual a como se guardó.
pub async fn finds_an_inserted_community_by_slug<R: CommunityRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = community("c-1", "rust-chile");
    insert(&adapter, &first).await;

    assert_eq!(find(&adapter, "rust-chile").await, Some(first));
}

/// "No existe" no es un error: `find_by_slug` devuelve `None` (ERR-1).
pub async fn unknown_slug_is_none_not_an_error<R: CommunityRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    assert_eq!(find(&adapter, "rust-chile").await, None);
}

/// El slug se compara entero: ni prefijo ni extensión de uno guardado.
pub async fn find_by_slug_matches_the_whole_slug<R: CommunityRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &community("c-1", "rust-chile")).await;

    assert_eq!(find(&adapter, "rust").await, None);
    assert_eq!(find(&adapter, "rust-chile-sur").await, None);
}

/// Con varias comunidades, cada slug encuentra la suya.
pub async fn finds_each_community_by_its_own_slug<R: CommunityRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let chile = community("c-1", "rust-chile");
    let peru = community("c-2", "rust-peru");
    insert(&adapter, &chile).await;
    insert(&adapter, &peru).await;

    assert_eq!(find(&adapter, "rust-chile").await, Some(chile));
    assert_eq!(find(&adapter, "rust-peru").await, Some(peru));
}

/// Un alta con un slug libre responde `Inserted`.
pub async fn insert_with_a_free_slug_is_inserted<R: CommunityRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    assert_eq!(
        insert(&adapter, &community("c-1", "rust-chile")).await,
        CommunityInsertion::Inserted
    );
}

/// Un alta con un slug ocupado responde `SlugTaken` y no guarda nada: la
/// comunidad que ya tenía el slug sigue intacta.
pub async fn insert_with_a_taken_slug_is_slug_taken<
    R: CommunityRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = community("c-1", "rust-chile");
    insert(&adapter, &first).await;

    let second = community("c-2", "rust-chile");

    assert_eq!(
        insert(&adapter, &second).await,
        CommunityInsertion::SlugTaken
    );
    assert_eq!(find(&adapter, "rust-chile").await, Some(first));
}

/// Un id repetido no es una respuesta del almacén: es el generador de ids
/// roto, como una clave primaria violada. Es `Fault` y no reemplaza nada.
pub async fn insert_with_an_existing_id_is_a_fault<
    R: CommunityRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = community("c-1", "rust-chile");
    insert(&adapter, &first).await;

    let outcome = adapter.insert(&community("c-1", "rust-peru")).await;

    assert!(
        outcome.is_err(),
        "contrato: un id repetido es Fault: {outcome:?}"
    );
    assert_eq!(find(&adapter, "rust-peru").await, None);
    assert_eq!(find(&adapter, "rust-chile").await, Some(first));
}

/// `save` actualiza la comunidad con el mismo id: no la duplica ni deja
/// visible el estado anterior. El slug no cambia en una actualización.
pub async fn save_replaces_the_community_with_the_same_id<
    R: CommunityRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &named("c-1", "rust-chile", "Rust Chile")).await;
    let renamed = named("c-1", "rust-chile", "Rust en Chile");

    save(&adapter, &renamed).await;

    assert_eq!(find(&adapter, "rust-chile").await, Some(renamed));
}

/// `save` no cambia el slug: es inmutable una vez dado de alta, y cambiarlo
/// pasaría por alto la unicidad que garantiza `insert` (PER-3). Actualiza el
/// resto del agregado y conserva el slug guardado.
pub async fn save_keeps_the_stored_slug<R: CommunityRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &named("c-1", "rust-chile", "Rust Chile")).await;

    save(&adapter, &named("c-1", "rust-peru", "Rust en Chile")).await;

    assert_eq!(
        find(&adapter, "rust-chile").await,
        Some(named("c-1", "rust-chile", "Rust en Chile"))
    );
    assert_eq!(find(&adapter, "rust-peru").await, None);
}

/// `save` no es un alta: con un id desconocido no crea nada (el alta, con su
/// unicidad, es `insert`).
pub async fn save_does_not_create_an_unknown_community<
    R: CommunityRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    save(&adapter, &community("c-1", "rust-chile")).await;

    assert_eq!(find(&adapter, "rust-chile").await, None);
}

/// Cuántos hilos compiten por un mismo slug en cada ronda del caso concurrente.
pub const CONTENDERS: usize = 8;

/// Rondas del caso concurrente, cada una con su slug: una carrera que se
/// pierde a veces se ve en alguna ronda.
pub const ROUNDS: usize = 20;

/// Slug de una ronda: solo letras y guiones (`race-a`, `race-b`…).
fn race_slug(round: usize) -> String {
    let letter = char::from(b'a' + u8::try_from(round % 26).expect("invariante: < 26"));
    format!("race-{letter}")
}

fn contender_id(round: usize, contender: usize) -> String {
    format!("c-{round}-{contender}")
}

/// Un competidor del caso concurrente: un id propio, el slug de la ronda.
pub async fn contend_for_a_slug<R: CommunityRepository>(
    adapter: &R,
    round: usize,
    contender: usize,
) -> CommunityInsertion {
    let contender_community = community(&contender_id(round, contender), &race_slug(round));
    insert(adapter, &contender_community).await
}

/// En una ronda, exactamente un competidor guarda; los demás ven `SlugTaken`.
/// Devuelve el índice del ganador.
pub fn one_contender_wins(round: usize, outcomes: &[CommunityInsertion]) -> usize {
    let winners: Vec<usize> = outcomes
        .iter()
        .enumerate()
        .filter(|(_, o)| **o == CommunityInsertion::Inserted)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        winners.len(),
        1,
        "contrato: un solo alta gana el slug en la ronda {round}: {outcomes:?}"
    );
    assert_eq!(outcomes.len(), CONTENDERS);
    winners[0]
}

/// Después de la ronda, el slug es del ganador.
pub async fn the_slug_belongs_to_the_winner<R: CommunityRepository>(
    adapter: &R,
    round: usize,
    winner: usize,
) {
    let found = find(adapter, &race_slug(round)).await;
    assert_eq!(
        found.map(|c| c.id().as_str().to_string()),
        Some(contender_id(round, winner)),
        "contrato: el slug de la ronda {round} es del ganador"
    );
}

/// Genera un `#[test]` por caso del contrato de `CommunityRepository`.
///
/// - `new_adapter`: expresión que construye un adaptador nuevo y vacío. Se
///   evalúa en un módulo hijo del que invoca la macro (`use super::*`), y
///   siempre dentro de un future que ejecuta `run`: puede esperar (`.await`),
///   y un adaptador con IO real crea ahí su pool, en su runtime.
/// - `attributes` (opcional): atributos para cada test generado. Una batería
///   contra una base en un contenedor lleva `attributes: [ignore = "…"]` y
///   corre con `-- --ignored` (README del stack, «Persistencia»).
/// - `run`: cómo ejecutar cada future (`block_on`, o un runtime real). El caso
///   concurrente lo llama desde varios hilos a la vez: un adaptador con IO
///   real le pasa una función que entra a un runtime compartido.
///
/// Un caso nuevo se agrega aquí y como `async fn` arriba.
#[macro_export]
macro_rules! community_repository_contract {
    (new_adapter: $new_adapter:expr, run: $run:expr $(,)?) => {
        $crate::community_repository_contract! {
            new_adapter: $new_adapter,
            run: $run,
            attributes: [],
        }
    };
    (
        new_adapter: $new_adapter:expr,
        run: $run:expr,
        attributes: [$($attribute:meta),* $(,)?] $(,)?
    ) => {
        mod community_repository_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::community_repository as contract;

            #[test]
            $(#[$attribute])*
            fn finds_an_inserted_community_by_slug() {
                ($run)(contract::finds_an_inserted_community_by_slug(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn unknown_slug_is_none_not_an_error() {
                ($run)(contract::unknown_slug_is_none_not_an_error(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn find_by_slug_matches_the_whole_slug() {
                ($run)(contract::find_by_slug_matches_the_whole_slug(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn finds_each_community_by_its_own_slug() {
                ($run)(contract::finds_each_community_by_its_own_slug(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_a_free_slug_is_inserted() {
                ($run)(contract::insert_with_a_free_slug_is_inserted(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_a_taken_slug_is_slug_taken() {
                ($run)(contract::insert_with_a_taken_slug_is_slug_taken(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_an_existing_id_is_a_fault() {
                ($run)(contract::insert_with_an_existing_id_is_a_fault(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn save_replaces_the_community_with_the_same_id() {
                ($run)(contract::save_replaces_the_community_with_the_same_id(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn save_keeps_the_stored_slug() {
                ($run)(contract::save_keeps_the_stored_slug(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn save_does_not_create_an_unknown_community() {
                ($run)(contract::save_does_not_create_an_unknown_community(|| async { $new_adapter }));
            }

            /// PER-3: en cada ronda, altas concurrentes del mismo slug en hilos
            /// reales, soltadas a la vez por una barrera.
            #[test]
            $(#[$attribute])*
            fn concurrent_inserts_of_a_slug_keep_one() {
                let adapter = ($run)(async { $new_adapter });
                for round in 0..contract::ROUNDS {
                    let barrier = std::sync::Barrier::new(contract::CONTENDERS);
                    let outcomes: Vec<_> = std::thread::scope(|scope| {
                        let contenders: Vec<_> = (0..contract::CONTENDERS)
                            .map(|contender| {
                                let (adapter, barrier) = (&adapter, &barrier);
                                scope.spawn(move || {
                                    barrier.wait();
                                    ($run)(contract::contend_for_a_slug(adapter, round, contender))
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
                    let winner = contract::one_contender_wins(round, &outcomes);
                    ($run)(contract::the_slug_belongs_to_the_winner(
                        &adapter, round, winner,
                    ));
                }
            }
        }
    };
}
