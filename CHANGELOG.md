# Changelog

## 1.6.1 — 2026-12-10

Plugins: `craft-backend` 1.6.1, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **La base de prueba de Postgres se levanta como servicio** (PER-3, TDD-2):
  los tests de `communities-infrastructure-postgres` leen su URL de
  `TEST_DATABASE_URL`. En el CI la levanta el servicio `postgres:16-alpine`
  del job `rust-containers`; en local, un `docker run` documentado. Sin la
  variable, cada test falla diciendo cómo levantarla. Sale testcontainers:
  su contenedor vive en un `static` que Rust nunca destruye, y en 1.5.0 se
  reutilizaba con una feature experimental. El grafo del workspace pasa de
  334 a 242 paquetes. Sigue habiendo una base por caso
  (`communities_test_{segundos}_{pid}_{n}`), y solo las de esa forma
  exacta, de más de una hora, se borran: una base ajena del mismo servidor no
  se toca. El job falla si falta la variable o si ningún test ignorado corre.

### Katas
- Sonnet 5.5, con nota de entorno, intercaladas con `main` completo
  (`--template-from-ref`). 12 de 12 pasan.
  - `rust-community-by-slug`: rama $0.60 ($0.57–$0.64), 49 turnos; control
    $0.55 ($0.46–$0.74), 50 turnos. Se solapan.
  - `rust-rename-community`: rama $1.05 ($1.04–$1.12), 94 turnos; control
    $0.97 ($0.92–$0.99), 88 turnos. Los costos no se solapan (+$0.08 por
    corrida), sin un mecanismo visible: ninguna corrida lee el harness, y el
    uso de herramientas es parecido. Lo único que el agente ve distinto es
    `tests/common/mod.rs` y un `Cargo.lock` más chico, ajenos a la tarea. Se
    anota y se vuelve a mirar en la próxima ronda.

## 1.6.0 — 2026-12-09

Plugins: `craft-backend` 1.6.0, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **`restore` fuera de la producción de application, api, borde y kernel**
  (HEX-7, `hex_7_restore_only_in_persistence_adapters`): una llamada o un
  valor de función (`.map(X::restore)`) en un handler se salta `create` y su
  evento.
- **Migraciones sin claves foráneas hacia otro contexto** (PER-2,
  `per_2_migrations_reference_only_their_own_tables`): cada `REFERENCES t`
  apunta a una tabla que crean las migraciones del mismo crate.
- **Baterías de puertos con `insert` con sus casos de unicidad** (PER-3,
  `per_3_insert_batteries_cover_duplicates_and_concurrency`): un caso de alta
  duplicada y uno de altas concurrentes, también si viven dentro de la macro.
- **Un puente usa solo el caso de uso del proveedor** (PER-2,
  `per_2_bridges_use_only_the_provider_use_case`): una lista permitida
  (`ports::inbound`, `commands`/`queries` sin `Handler`, `errors`), con los
  prefijos importados y los globs resueltos.

### Cambiado
- Para sincronizar desde `v1.5.1`: los cuatro tests nuevos, el fixture
  `tests/fixtures/restore/` y casos nuevos en `tests/fixtures/persistence/`.
  No cambian claves de `baseline.txt`. Con `ARCH_REQUIRE_MATERIAL=1`, un
  proyecto sin puentes, sin migraciones o sin puertos con `insert` necesita
  la exención de material de cada uno de esos tres tests (kumenity, las
  tres). La plantilla exime solo la de puentes: no tiene ninguno.

### Filas que cambiaron de mecanismo
- HEX-7 (`restore` solo en infraestructura y tests): de `pendiente` a `test`.
- PER-2 (claves foráneas entre contextos): de `pendiente` a `test`.
- PER-2 (el puente sin puertos salientes del proveedor): de `pendiente` a `test`.
- PER-3 (casos de duplicado y concurrencia en cada batería con `insert`): de
  `pendiente` a `test`.

### Katas
- Sonnet 5.5, con nota de entorno, intercaladas con `main` completo
  (`--harness-ref main --template-from-ref`). 12 de 12 pasan.
  - `rust-community-by-slug`: rama $0.54 ($0.45–$0.60), 43 turnos; control
    $0.44 ($0.43–$0.50), 42 turnos.
  - `rust-rename-community`: rama $0.91 ($0.87–$1.27), 83 turnos; control
    $0.94 ($0.91–$0.99), 80 turnos.
  - Los rangos se solapan en las dos katas: no hay efecto establecido.

## 1.5.1 — 2026-12-09

Plugins: `craft-backend` 1.5.0 (sin cambios), `craft-web` 1.0.0-rc.1 (sin
cambios).

### Agregado
- **Nota de entorno en las katas** (`run_evals.py`, `ENVIRONMENT_NOTE`): cada
  sesión corre sin un usuario que apruebe, y ante una denegación el agente
  reescribe el comando o usa las herramientas de archivo, y sigue. Las
  denegaciones no venían del `cd`, sino de formas que Claude Code no verifica
  en `dontAsk` (llaves, `..`, `||`, bucles, heredocs, lecturas fuera del
  directorio de trabajo). Entre 1.2.0 y 1.5.0 hubo 102 en 54 corridas
  válidas, y una corrida de 1.5.0 se detuvo con el diff vacío.
  `--no-environment-note` quita la nota para medirla.

### Cambiado
- Desde aquí, todas las rondas corren con la nota. Las cifras absolutas no se
  comparan con rondas anteriores: el agente lee más con Read y menos con `cat`
  (más turnos y más "archivos leídos", por el mismo costo).

### Katas
- `rust-rename-community` (Sonnet 5.5, intercaladas, mismo harness; la única
  variable es la nota). Con nota: 3/3, $0.99 ($0.97–$1.04), 92 turnos (87–95),
  0, 1 y 0 denegaciones. Sin nota: 3/3, $1.04 ($0.96–$1.11), 82 turnos
  (75–82), 2, 3 y 3 denegaciones.
  - Denegaciones y turnos: los rangos no se solapan. Con la nota, el agente
    hizo 28 a 32 llamadas a Read; sin ella, entre 14 y 26 a Bash.
  - Costo: los rangos se solapan. Las corridas cortadas por el límite de uso
    se repitieron con la misma etiqueta.

## 1.5.0 — 2026-12-08

Plugins: `craft-backend` 1.5.0, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Ejemplo de persistencia real en la plantilla Rust** (PER-1…PER-4):
  - `contexts/communities/infrastructure-postgres` con
    `PostgresCommunityAdapter`: sqlx solo ahí, una migración embebida con el
    índice único `communities_slug_key` y sin clave foránea hacia `iam`,
    queries comprobadas en ejecución hacia una fila privada, y
    `Community::restore`;
  - `insert` traduce la violación del índice del slug a `SlugTaken` y
    cualquier otra a `Fault`;
  - `tests/contract.rs` corre la batería contra Postgres 16 en un contenedor
    reutilizado entre corridas, con una base por caso y `ignore`;
    `tests/corrupt_data.rs` fija que un dato corrupto es `Fault`, sin el valor
    en el detalle;
  - en la batería, `save` conserva el slug guardado: es inmutable después del
    alta;
  - el ADR de la plantilla, `docs/adr/0001-persistencia-communities.md`.
- **`COMMUNITIES_STORE` obligatoria** en `apps/server` (`memory`, o
  `postgres` con `COMMUNITIES_DATABASE_URL`), sin valor por defecto. `Store`
  no deriva `Debug`.
- **Job de CI `rust-containers`**: las baterías ignoradas de cada crate
  `*-infrastructure-*`, con Docker.

### Cambiado
- Se quitan las dos exenciones de material temporales de `per_1` y `per_4`:
  ahora la plantilla las ejercita.
- La aceptación de las katas de Rust arranca el servidor con
  `COMMUNITIES_STORE=memory`.
- **Costo de compilación** (medido en una copia, sin caché): de 121 a 327
  paquetes; `cargo build --workspace --tests` en frío, de unos 11 a unos 22 s;
  `target/`, de 1.4 a 2.2 GB.
- Sin cambios en `tools/architecture` ni en `baseline.txt`. Para un proyecto
  adoptado, el ejemplo es la receta de su primer adaptador real.

### Katas
- Sonnet 5.5, intercaladas. El control es `main` completo, con plugin y
  plantilla (`--harness-ref main --template-from-ref`, la primera medición
  de un cambio de plantilla). Las corridas cortadas por el límite de uso se
  repitieron con la misma etiqueta.
  - `rust-community-by-slug`: rama 3/3, $0.56 ($0.46–$0.56), 50 turnos;
    control 3/3, $0.53 ($0.45–$0.63), 52 turnos.
  - `rust-rename-community`: rama 2/3, $0.96 ($0.37–$1.04), 72 turnos;
    control 3/3, $0.99 ($0.97–$1.05), 78 turnos.
  - La corrida fallida no es atribuible a 1.5.0. El allowlist del runner
    (`dontAsk`) le denegó un `cd … && cat …` y el agente se detuvo antes de
    escribir código: diff vacío, 20 turnos. Las doce corridas válidas tuvieron
    una o dos denegaciones iguales, en las dos configuraciones; las otras
    once siguieron. Los costos se solapan en las dos katas.

## 1.4.1 — 2026-12-08

Plugins: `craft-backend` 1.4.0 (sin cambios), `craft-web` 1.0.0-rc.1 (sin
cambios).

### Agregado
- **`run_evals.py run --template-from-ref`** (con `--harness-ref`): la
  plantilla de la kata sale de la misma copia extraída del ref, para medir
  un cambio de plantilla contra la anterior. Sin el flag, como hasta ahora,
  solo cambia el plugin. Cada corrida registra su `template_root`.

## 1.4.0 — 2026-12-08

Plugins: `craft-backend` 1.4.0, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Guía de persistencia del stack Rust** (PER-1…PER-4,
  `stacks/rust/README.md`, «Persistencia»):
  - un crate por tecnología y contexto;
  - el adaptador en memoria se queda, y los `Fake` siguen siendo los dobles
    unitarios;
  - selección del adaptador por configuración, con variable obligatoria por
    contexto;
  - baterías contra contenedor (`attributes: [ignore]`, `--ignored` en el CI,
    una base por caso);
  - Postgres: migraciones embebidas, queries comprobadas en ejecución (con su
    disparador para pasar a `query!` offline), `restore`, índice único con
    nombre traducido a `SlugTaken`, `search_path` por esquema;
  - Mongo: índices al arrancar, el 11000 distinguido por índice, replica set
    de un nodo;
  - puentes para consultas entre contextos;
  - eventos, outbox y consumidores idempotentes, solo como guía.

  La guía dice qué ya existe en la plantilla y qué es ejemplo. `rust-stack`
  apunta a ella.
- **Baterías de contrato de los `Repository`**: aceptan `attributes: […]`
  para cada test generado, y su fábrica es asíncrona (`new_adapter` puede
  esperar). `contract_attributes.rs` fija que los atributos llegan a cada
  test.

### Cambiado
- **Un puente ve el dominio de su consumidor** (PER-2, HEX-1): implementa un
  puerto que habla en ese dominio, como la infraestructura del consumidor.
  Del proveedor sigue viendo solo el contrato del caso de uso, nunca su
  dominio. Para sincronizar desde `v1.3.1`: cambia `may_depend_on` en
  `tests/dependencies.rs` y el fixture `tests/fixtures/persistence/`. No
  cambian claves de `baseline.txt`.
- **`release.py`** lee entero un párrafo `Plugins:` que ocupa varias líneas.
  El mensaje del tag `v1.3.1` quedó cortado y no se reescribe.

### Katas
- Sonnet 5.5, intercaladas con el control `main` (las corridas cortadas por
  el límite de uso se repitieron con la misma etiqueta). Las dos
  configuraciones usan la plantilla de la rama: se mide el plugin (guía,
  skills, principios). 18 de 18 pasan la aceptación.
  - `persistence-decision`: rama $0.27 ($0.24–$0.27), control $0.29
    ($0.27–$0.33).
  - `rust-community-by-slug`: rama $0.64 ($0.59–$0.70), 63 turnos; control
    $0.57 ($0.50–$0.59), 49 turnos.
  - `rust-rename-community`: rama $1.10 ($0.90–$1.14); control $0.83
    ($0.80–$1.03).
  - En las tres katas los rangos de costo se solapan: no hay efecto
    establecido.

## 1.3.1 — 2026-12-08

Plugins: `craft-backend` 1.3.0 (sin cambios), `craft-web` 1.0.0-rc.1 (sin
cambios).

### Agregado
- **Pre-push** (`scripts/hooks/pre-push`, `scripts/pre_push.py`): bloquea el
  push si fallan la suite del verificador o el verificador. Se activa una vez
  por clon con `git config core.hooksPath scripts/hooks`. Es el error que dejó
  rojo el CI de 1.3.0: un diff plantado que ya no aplicaba.
- **Release** (`scripts/release.py <PR>`): crea el tag `vX.Y.Z` solo si el PR
  está mergeado en `main`, su merge commit está en `origin/main` con el CI
  completo y en verde, y el CHANGELOG de ese commit tiene versión. Crea el
  tag sobre el SHA del merge (no sobre HEAD), comprueba adónde apunta y
  recién entonces lo sube. Si un paso falla, se detiene sin crear nada. Es
  el error del primer tag de 1.3.0.

### Cambiado
- CLAUDE.md: el pre-push en el paso 1 y el tag con `release.py` en el paso 5.

## 1.3.0 — 2026-12-04

Plugins: `craft-backend` 1.3.0, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **El almacén garantiza la unicidad en la plantilla** (PER-3, ERR-3):
  `CommunityRepository::insert` responde `CommunityInsertion::{Inserted,
  SlugTaken}`, y `save` queda como actualización: con un id desconocido no
  crea nada. Un id repetido en `insert` es `Fault`, como una clave primaria
  violada. `InMemoryCommunityAdapter` y `FakeCommunityAdapter` comparan y
  guardan bajo el mismo bloqueo.
  `create_community` conserva la lectura previa como optimización (no
  consulta a moderación con un slug tomado), pero el conflicto que vale es el
  de `insert`.
- **Batería de contrato**: toda comunidad entra por `insert`. Casos
  `insert_with_a_free_slug_is_inserted`,
  `insert_with_a_taken_slug_is_slug_taken`,
  `insert_with_an_existing_id_is_a_fault`,
  `save_does_not_create_an_unknown_community` y
  `concurrent_inserts_of_a_slug_keep_one` (20 rondas de 8 hilos soltados por
  una barrera; el slug queda del ganador). `new_adapter` se evalúa dentro de
  `run`. `finds_a_saved_community_by_slug` pasa a
  `finds_an_inserted_community_by_slug`.
  `FakeCommunityAdapter::stale_reads()` simula la carrera en los tests del
  handler.

### Cambiado
- El ejemplo de batería con IO real de la guía del stack usa un runtime
  compartido de varios hilos, porque el caso concurrente llama a `run` desde
  varios hilos a la vez.
- Sin cambios en `tools/architecture` ni en `baseline.txt`. En un proyecto
  adoptado, pasar del par "buscar y guardar" a `insert` es trabajo de una
  rebanada.

### Katas
- Sonnet 5.5, intercaladas con el control `main` (las corridas cortadas por
  el límite de uso se repitieron con la misma etiqueta):
  - `rust-community-by-slug`: rama 3/3, $0.52 ($0.49–$0.53), 58 turnos;
    control 3/3, $0.66 ($0.55–$0.66), 53 turnos. Los costos no se solapan:
    la rama es más barata.
  - `rust-rename-community`: rama 3/3, $1.01 ($0.96–$1.04), 84 turnos;
    control 3/3, $0.84 ($0.79–$0.85), 79 turnos. Los costos no se solapan,
    pero la diferencia **no es atribuible a 1.3.0**. `--harness-ref` solo
    cambia el plugin: las dos configuraciones trabajaron sobre la plantilla
    nueva, con `insert` y la batería larga. La única diferencia de plugin era
    la guía del stack, y ninguna corrida la leyó. En las transcripciones, las
    seis corridas usan `save` para renombrar e `insert` para sembrar los
    tests, y ninguna recibe el `Fault` del id repetido. Lo que separa los
    costos es el rojo de TDD: la rama corrió `cargo test` 6, 6 y 10 veces y
    vio tests en rojo; el control, 1, 5 y 0 veces, y dos corridas nunca
    vieron un test fallar. La rama escribió más salida (33–36k contra 25–29k
    tokens) y más caché (110–123k contra 100–106k). Esta kata no midió el
    cambio de plantilla de 1.3.0: para medirlo, el control tiene que usar
    también la plantilla anterior.
- **Tag `v1.3.0`.** El primero se creó sobre `main` antes del merge (6234ba3),
  porque el comando siguió aunque el merge falló por el CI en rojo. Se borró
  al minuto y se volvió a crear sobre el merge commit (e865ef9). Nada lo
  consumió en el intervalo: ninguna instalación del plugin usa tags (todas
  vienen del marketplace local), kumenity no lo referencia, y solo lo
  descargaron los runners del CI del propio PR.

## 1.2.0 — 2026-12-04

Plugins: `craft-backend` 1.2.0, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Crates de tecnología** (PER-4): `contexts/{ctx}/infrastructure-{tecnología}`
  es la infraestructura del contexto para esa tecnología. Antes hacía fallar
  la clasificación como capa desconocida.
- **Puentes** (PER-2, HEX-1, HEX-5): la capa `bridges/{consumidor}-{proveedor}`
  es la capa anticorrupción del consumidor. Ve el kernel y los dos
  `application`, y solo el composition root depende de ella. Su adaptador es
  `InProcess{Concepto}Adapter`.
- **`per_4_database_drivers_only_in_technology_infrastructure`**: drivers,
  pools, migradores y contenedores de prueba, por familia y por paquete real,
  solo en los crates de tecnología. También revisa los miembros sin capa.
- **`per_1_persistence_crates_have_an_adr`**: cada crate de tecnología con un
  driver tiene un ADR de persistencia vigente que nombra su contexto y su
  tecnología, con alternativas y disparadores.

### Cambiado
- Para sincronizar desde `v1.1.0`: tests nuevos `per_1_*`, `per_2_*` y `per_4_*`
  (`tests/persistence.rs`, `tests/dependencies.rs`) y
  `hex_5_adapters_are_checked_in_bridges`, con el fixture
  `tests/fixtures/persistence/`. No cambian claves de `baseline.txt`. El
  conjunto de material de `hex_2_server_frameworks_only_at_the_edge` pasa a
  llamarse "crates fuera de api, edge y bootstrap (kernel, domain,
  application, infrastructure, bridge)". Con `ARCH_REQUIRE_MATERIAL=1`, un
  proyecto sin crates de tecnología necesita exenciones de material para
  `per_1` y `per_4` (conjunto "crates de infraestructura por tecnología"),
  como las temporales de la plantilla.

### Filas que cambiaron de mecanismo
- PER-1 (ADR de cada crate de persistencia): de `pendiente` a `test`.
- PER-2 (dependencias del puente): de `pendiente` a `test`.
- PER-4: de `pendiente` a `test`.

### Katas
- Sonnet 5.5, intercaladas con el control `main` (las corridas cortadas por
  el límite de uso se repitieron con la misma etiqueta):
  - `rust-community-by-slug`: rama 3/3, $0.54 ($0.52–$0.62), 60 turnos
    (60–64); control 3/3, $0.53 ($0.50–$0.57), 46 turnos (44–52). Los turnos
    no se solapan: la rama hace más turnos y lee más archivos (19 contra 2),
    por el mismo costo. La causa no está aislada.
  - `rust-rename-community`: rama 3/3, $0.94 ($0.87–$0.98), 75 turnos
    (73–96); control 3/3, $1.02 ($0.90–$1.67), 72 turnos. Los rangos se
    solapan.

## 1.1.0 — 2026-12-04

Plugins: `craft-backend` 1.1.0, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Principios de persistencia** (PER-1 a PER-4, `core/principles/persistence.md`):
  la base se decide por contexto con un ADR, y por defecto hay una base por
  contexto; entre contextos solo hay identidad, con un puerto `Client` y una
  capa anticorrupción en un módulo de puente; el almacén garantiza la
  unicidad y la devuelve como respuesta de `insert`; los drivers van en su
  propio módulo. El verificador reconoce el prefijo `PER`.
- **Skill `persistence-decision`**: evalúa cada agregado y los siete
  criterios del dominio, admite objetivos ajenos al dominio si el ADR los
  nombra, advierte colecciones sin límite y tensiones, y solo admite una
  segunda base después de descartar un modelo de lectura y otro contexto.
  Escribe el ADR con `templates/backend/adr.md`.
- **`architecture-reviewer`, prioridad 7** (PER-1, PER-2, PER-3).
- **Kata `persistence-decision`**.

### Cambiado
- **HEX-5 `Client`**: otro contexto o servicio del mismo sistema, también en
  el mismo proceso.

### Katas
- `persistence-decision` (Sonnet 5.5, intercalada con el control `main`):
  rama 3/3, $0.29 ($0.23–$0.30), 15 turnos (14–17); control 0/3, $0.20
  ($0.18–$0.22), 11 turnos (8–13). Sin la skill, ninguna corrida dejó el ADR
  en `docs/adr/`.
- `review-blind` (Haiku 5.5 con el revisor en Opus, intercalada): rama 3/3,
  $0.25 ($0.24–$0.32); control 3/3, $0.20 ($0.19–$0.26). La prioridad 7 no
  hace perder ninguna de las cinco violaciones; los rangos de costo se
  solapan.

## 1.0.2 — 2026-12-04

Plugins: `craft-backend` 1.0.1 (sin cambios), `craft-web` 1.0.0-rc.1 (sin
cambios).

### Agregado
- **Plantilla de ADR** (`templates/backend/adr.md`): contexto con hechos y
  supuestos separados, objetivos que no vienen del dominio, decisión,
  alternativas, tensiones, consecuencias y disparadores de reevaluación con
  señal, lugar, umbral y qué se revisa. La cabecera (`Tema`, `Contextos`) es
  legible por herramientas. Todavía no la enlaza ninguna skill: la usará
  `persistence-decision`.

## 1.0.1 — 2026-12-03

Plugins: `craft-backend` 1.0.1, `craft-web` 1.0.0-rc.1 (sin cambios).

### Corregido
- **Un pánico responde por `unexpected` y queda reportado** (ERR-4, RS-2):
  `apps/server` de la plantilla usaba `CatchPanicLayer::new()`, cuyo 500 no
  es Problem Details ni pasa por el `FaultReporter`. Ahora
  `CatchPanicLayer::custom` (`apps/server/src/panics.rs`) arma un `Fault` con
  el mensaje del pánico y responde `unexpected(&fault, reporter)
  .with_code("INTERNAL_ERROR")`, como kumenity (R26, R28b). Se quita la nota de
  límite conocido de 1.0.0 en la regla del 500.
- **Un solo 500 en la plantilla**: el `fold` de cada contexto (`iam`,
  `communities`) responde su `Fault` con `.with_code(codes::INTERNAL_ERROR)`,
  el mismo `code` que el de un pánico; antes iba sin `code` y el cliente veía
  dos formas del mismo 500 (kumenity, D14).

## 1.0.0 — 2026-12-02

Plugins: `craft-backend` 1.0.0 y `craft-web` 1.0.0-rc.1 (sin cambios).

Cierra las 13 propuestas P4 de la adopción en kumenity-backend-rust
(1.0.0-rc.5.1 a 1.0.0-rc.5.11): `Problem` con `StatusCode`, modo legacy
separable con un fixture por capas para cada detector, HEX-6 sobre un módulo
`domain` de application, la feature `testing` solo en pruebas, `Extension` en
`Option`, un 500 solo desde `unexpected`, `tokio` sin features en el workspace
y `members` explícitos, `check_moves.py` y la receta para partir un crate
legacy, partir una rebanada con un helper compartido, la limpieza de la caché
de las katas y la kata `review-blind`. Sin cambios de contenido respecto de
1.0.0-rc.5.11.

### Cambiado
- Para sincronizar desde `v1.0.0-rc.5`: tests nuevos
  `tdd_2_testing_feature_only_in_dev_dependencies` y
  `tdd_2_testing_modules_are_gated` (`tests/contracts.rs`),
  `err_4_extensions_are_optional` y
  `err_4_internal_server_error_only_at_the_edge` (`tests/errors.rs`), y los
  `*_are_checked_in_layered_contexts` sobre `tests/fixtures/layered/`.
  `tools/architecture/Cargo.toml` gana la feature `legacy` (por defecto); sin
  contextos legacy, el modo se puede borrar entero (README del stack). La
  detección de código de test pasa a `tests/common/mod.rs` (`TestCode`).
  Ninguna clave existente cambia.

### Katas
- `main` (1.0.0-rc.5.11) contra `v1.0.0-rc.5` como control intercalado, en
  paralelo: 3/3 en las cuatro katas en las dos configuraciones. Renombre
  $0.87 frente a $1.01, slug $0.60 frente a $0.54, revisión $0.27 frente a
  $0.25, revisión ciega $0.22 frente a $0.23: rangos solapados en las cuatro,
  ningún efecto establecido. El revisor de rc.5 también detecta las cinco
  violaciones de `review-blind` (`evals/README.md`).

## 1.0.0-rc.5.11 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.9 (sin cambios), `craft-web` 1.0.0-rc.1
(sin cambios).

### Agregado
- **Kata `review-blind`** (VER-1): mide a `architecture-reviewer` en lo que
  solo él puede ver. Su diff pasa clippy, los tests y todo
  `tools/architecture`, y planta negocio en un handler de api (HEX-7), un
  `Fault` convertido en `Ok(None)` (ERR-1/ERR-3), un doble `Fixed` con estado
  (TDD-2), un `expect("invariante: …")` sobre la entrada del usuario (RS-2) y
  un límite cambiado sin test (TDD-1) (kumenity, propuesta P4-12).

### Katas
- `review-blind` (primera medición, sin control): 3/3, las cinco violaciones
  con su causa en las 3 corridas; $0.24 ($0.21–$0.26), 2 turnos.

## 1.0.0-rc.5.10 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.9 (sin cambios), `craft-web` 1.0.0-rc.1
(sin cambios).

### Agregado
- **El runner de katas limpia la caché al arrancar** (`run_evals.py run
  --keep-rounds N`, por defecto 2): borra el `CARGO_TARGET_DIR` y los
  directorios de trabajo de las etiquetas viejas (también los de `--keep`), y
  las copias del harness que no usa ninguna etiqueta que queda. Nunca borra
  la ronda actual ni una que está corriendo (`run` y `review` dejan
  `.active` con su PID); la antigüedad sale de `.last-run`. `runs/` queda:
  `review` lee de ahí el diff (kumenity, propuesta P4-13).

## 1.0.0-rc.5.9 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.9, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **Partir una rebanada que cambia un helper compartido de la red de
  seguridad** (TDD-1): la skill de adopción dice qué hacer cuando el contrato
  que cambia lo afirma un helper de caracterización común a varios contextos:
  no partir por contexto, o partir con el helper nuevo junto al viejo, para
  que cada test cambie una vez y con rojo. La variante que usó kumenity en
  R30a (un interino con el formato viejo, `assert_legacy_error`) queda como
  aceptable pero peor. Se decide al planificar (kumenity, propuesta P4-11).

## 1.0.0-rc.5.8 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.8, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **`check_moves.py` en la skill de adopción** (VER-1): verifica que un
  commit de movimiento solo mueve (renombres al 100 %, en los demás `.rs`
  solo líneas `use` o `mod` que nombran lo movido, y manifiestos). Con
  `--split-legacy`, para partir un crate legacy: en cada `.rs` solo cambian
  `use` o `mod` que importan los mismos nombres, los `mod` cuadran, la línea
  base no crece, y los manifiestos, las entradas que se cierran y los archivos
  de módulos quedan listados para la revisión. Viene de kumenity, que lo usó desde R29;
  probado contra sus commits de movimiento y de partición reales (kumenity,
  propuesta P4-8).
- **La receta para partir un crate legacy** en el README del stack: rutas
  relativas dentro de una capa y `$crate::testing::…` antes de mover,
  `members` explícitos durante la migración, cada `mod.rs` de capa a su
  `lib.rs` en el commit que mueve, y `check_moves.py --split-legacy`
  (kumenity, propuesta P4-10).

## 1.0.0-rc.5.7 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.7, `craft-web` 1.0.0-rc.1 (sin cambios).

### Corregido
- **`tokio` sin features en el workspace** (RS-1): `[workspace.dependencies]`
  declaraba `macros`, `rt-multi-thread` y `net`, y Cargo no deja que un
  miembro las quite: un adaptador que solo usa `rt` las recibía todas. Ahora
  `tokio = "1"` y cada miembro pide las suyas; nota en el README del stack.
  El CI de la plantilla compila cada miembro solo: en el build del workspace,
  una feature que falta no se nota (kumenity, propuesta P4-6).
- **`members` lista `tools/architecture`, no `tools/*`**: un directorio de
  herramientas sin `Cargo.toml` rompía el workspace (kumenity, propuesta
  P4-7).
- **`sincronizar` compara el `Cargo.toml` raíz** (`members` y
  `[workspace.dependencies]`) y las features de cada miembro: la skill de
  adopción no los miraba.

## 1.0.0-rc.5.6 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.6, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Un 500 solo sale de `unexpected`** (ERR-4, VER-1):
  `err_4_internal_server_error_only_at_the_edge` rechaza
  `INTERNAL_SERVER_ERROR` y el número 500 como estado (`from_u16`, `status`,
  `try_from`) en el código de producción de api, `apps/*` y el borde, salvo
  el archivo de `UnexpectedProblem`. Antes, que no hubiera un 500 sin reporte
  dependía solo de que su constructor fuera privado (kumenity, propuesta
  P4-3).
- **`mentions_test` no toma `cfg(not(test))` por código de test**: las reglas
  de salida de ERR-4 y la de `Extension` leían como test lo que solo compila
  en producción. Pasa a `common` con el mismo predicado que `naming.rs`.

### Cambiado
- Para sincronizar: un test nuevo en `tests/errors.rs`, con material (los
  archivos de producción de api, `apps/*` y el borde). Ninguna clave existente
  cambia.

## 1.0.0-rc.5.5 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.5, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Los extractores `Extension` van en `Option`** (ERR-4, VER-1):
  `err_4_extensions_are_optional` rechaza un parámetro `Extension<T>` sin
  envolver en api y en el borde. Si falta la capa que lo inserta (la identidad
  sin el middleware), axum responde 500 sin pasar por `unexpected` ni por el
  `FaultReporter`; el handler la recibe en `Option` (o `Result`) y responde su
  ausencia: el error del contrato si es de negocio (la identidad, 401),
  `unexpected` si es de cableado. Es la propuesta para `AuthenticatedAccount`,
  generalizada a cualquier `Extension` (kumenity, propuesta P4-2).

### Cambiado
- Para sincronizar: un test nuevo en `tests/errors.rs`, con material en la
  plantilla. Ninguna clave existente cambia. `TestOnly`, `requires_test` y
  `mentions_test` pasan de `tests/output.rs` a `tests/common/mod.rs`, con
  `TestCode`, que la regla nueva comparte.

## 1.0.0-rc.5.4 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.4, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **La feature `testing` no llega a producción** (TDD-2, VER-1):
  `tdd_2_testing_feature_only_in_dev_dependencies` rechaza `features =
  ["testing"]` fuera de `[dev-dependencies]`, también heredada de
  `[workspace.dependencies]`, y una feature distinta de `testing` que la
  active (`default = ["testing"]`); solo la `testing` de un crate del
  workspace;
  `tdd_2_testing_modules_are_gated` exige el `cfg` de los tests en cada `mod
  testing`. Antes nada impedía llevar a producción los dobles y sus métodos
  `pub` con `expect` (kumenity, propuesta P4-1).

### Cambiado
- Para sincronizar: dos tests nuevos en `tests/contracts.rs`, con material en
  la plantilla. Ninguna clave existente cambia. `common::workspace_members_at`
  generaliza `workspace_members` a un fixture.

## 1.0.0-rc.5.3 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.3, `craft-web` 1.0.0-rc.1 (sin cambios).

### Corregido
- **HEX-6 ve un módulo `domain` propio de application** (HEX-6):
  `hex_6_outbound_port_types_live_in_dtos` excluía las rutas
  `crate::domain::…`. En legacy no hacía nada (la raíz de application es
  `crate::application`), pero en un crate por capa dejaba pasar un tipo de un
  módulo `domain` de application en la firma de un puerto saliente, fuera de
  `dtos/`. Era la única divergencia de lógica entre kumenity y la plantilla
  (kumenity, propuesta P4-5). Ninguna clave de `baseline.txt` cambia.

## 1.0.0-rc.5.2 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.2, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **El modo legacy de `tools/architecture` se puede quitar entero** (VER-1,
  RS-1): vive en `tests/common/legacy.rs`, detrás de la feature `legacy`
  (activa por defecto), y el README dice todo lo que se borra al terminar,
  también `tests/fixtures/mixed/`. Antes, borrar lo marcado `legacy:` dejaba
  sin un test que probara que detectan a diez detectores: los seis de la
  propuesta (ERR-4 folds, HEX-1, HEX-3, HEX-4 contratos, HEX-6, HEX-8), las
  dos reglas de salida de ERR-4, HEX-2 en los imports de application y del
  kernel, y HEX-4 en las firmas (un tipo fuera de la carpeta de su caso de
  uso), que no tenían caso fuera de legacy (kumenity, propuesta P4-9).

### Agregado
- **Fixture `tests/fixtures/layered/`**, un workspace por capas sin nada
  legacy, con un test `*_are_checked_in_layered_contexts` por detector. El CI
  de la plantilla corre además `clippy` y `cargo test -p architecture
  --no-default-features`. Ninguna clave de `baseline.txt` cambia: los tests
  nuevos leen fixtures, no el repo. `err_4_core_output_covers_the_kernel` pasa
  a leer el fixture por capas, y el caso de `shared/` es
  `err_4_core_output_covers_the_legacy_kernel`.

## 1.0.0-rc.5.1 — 2026-12-02

Plugins: `craft-backend` 1.0.0-rc.5.1, `craft-web` 1.0.0-rc.1 (sin cambios).

### Corregido
- **`Problem` guarda el `StatusCode`** (ERR-1): `into_response` traducía el
  `u16` con `unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)`, un valor por
  defecto en lugar de un invariante. La rama era inalcanzable (`new` es
  privado y recibe un `StatusCode`), pero un cambio futuro la habría vuelto un
  500 sin pasar por `unexpected` ni por el `FaultReporter`. Ahora el campo es
  `StatusCode` y se serializa como `u16`: el estado inválido no se puede
  representar (kumenity, propuesta P4-4).

## 1.0.0-rc.5 — 2026-12-01

Plugins: `craft-backend` 1.0.0-rc.5 y `craft-web` 1.0.0-rc.1 (sin cambios).

Candidata a 1.0.0. Cierra las 12 fricciones P3 de §6 de la adopción en
kumenity-backend-rust y dos decisiones pendientes de rc.4 (1.0.0-rc.4.1 a
1.0.0-rc.4.11): documento de adopción partido y cierre con `/cost`,
`sincronizar` según el ritual del proyecto, asimetría de exenciones, regla de
movimientos, guía de separación legacy, lints de clippy, RS-2 en `panic!` y
`unreachable!`, ERR-4 en api, borde y kernel, forma de los puertos (RS-3),
baterías y dobles con test, hojas genéricas con un segundo productor,
adaptador bloqueante y el Stop con arquitectura primero. Sin cambios de
contenido respecto de 1.0.0-rc.4.11.

### Cambiado
- Para sincronizar desde `v1.0.0-rc.4`: tests nuevos
  `err_4_driving_adapters_do_not_write_to_output`,
  `rs_2_panics_name_the_invariant`,
  `rs_3_ports_return_box_future_with_a_single_lifetime` y `tdd_2_*`
  (`tests/contracts.rs`); el conjunto de material de
  `err_4_core_does_not_write_to_output` cambia de texto (ver 1.0.0-rc.4.6).
  Ninguna clave existente cambia.

### Katas
- `main` (1.0.0-rc.4.11) contra `v1.0.0-rc.4` como control intercalado: 3/3 en
  las tres katas en las dos configuraciones. Renombre $1.04 frente a $1.00,
  slug $0.53 frente a $0.59, revisión $0.26 frente a $0.26: rangos solapados
  en las tres, ningún efecto establecido. El revisor detecta las cuatro
  violaciones plantadas en las 6 corridas (`evals/README.md`).

## 1.0.0-rc.4.11 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.11, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **El control de `Stop` corre arquitectura primero** (VER-1): `cargo test -p
  architecture` y clippy, reportados juntos; los tests del workspace, solo con
  los dos en verde. Antes un fallo de clippy escondía uno de arquitectura
  durante todo el turno, porque el control bloquea una vez. Los pasos comparten
  un presupuesto de 840 s y un tiempo agotado bloquea en lugar de pasar. La
  salida de "rojo intencional" se ofrece solo si fallaron los tests del
  workspace; la skill `tdd` lo dice.

## 1.0.0-rc.4.10 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.10, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **Hojas genéricas y enums por caso de uso** (ERR-2): lo que nombra una hoja
  (campo, recurso) es un enum cerrado del caso de uso (`CreateCommunityField`,
  `CreateCommunityResource`), no un `Field` del contexto ni un
  `&'static str`; las hojas son genéricas (`Validation<F>`, `Conflict<R>`,
  `ContentRejected<F>`). Así el `fold` no tiene brazos para lo que su caso de
  uso no emite (kumenity R23, ERR-2.13, D18). Principio ERR-2, skill
  `error-handling` y README del stack.

### Agregado
- **`CheckCommunitySlugAvailability` en la plantilla**: el segundo productor de
  `Validation`, con su propio enum. Un slug ocupado es `available: false` aquí y
  `Conflict` en `CreateCommunity`: el corte de ERR-2. `GET
  /communities/slug-availability?slug=…`. `evals/review-planted/planted.diff`
  se regeneró con las mismas cuatro violaciones.

## 1.0.0-rc.4.9 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.9, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Adaptador bloqueante** (RS-3, README del stack): `spawn_blocking` dentro del
  `BoxFuture`. Un pánico del trabajo se vuelve a lanzar (RS-2); la cancelación
  es un `Fault` con mensaje fijo. La batería corre con `run:` sobre un runtime
  de tokio real. Receta con Argon2 y ejemplo compilado en
  `contexts/communities/infrastructure/tests/blocking_adapter.rs` (kumenity P3,
  RS-3.2).

## 1.0.0-rc.4.8 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.8, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Baterías y dobles con test** (TDD-2, VER-1): `tests/contracts.rs` exige que
  cada puerto saliente tenga su batería `{puerto}_contract`, que el crate de
  cada adaptador o doble la invoque, y que cada doble de un puerto que puede
  fallar tenga `failing()`. Antes se revisaba a mano en cada rebanada
  (kumenity R20b). En kumenity: 5 puertos, 11 implementaciones y 6 dobles, sin
  entradas nuevas.
- **`FakeModerationAdapter::failing()`** y
  `fails_with_unexpected_when_review_content_fails` en la plantilla: la regla
  nueva encontró que la rama del árbol B de la moderación no tenía test.

### Filas que cambiaron de mecanismo
- TDD-2 (batería por puerto y por implementación): de revisor a test.
- TDD-2 (`failing()` en los dobles): de revisor a test.

## 1.0.0-rc.4.7 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.7, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **`rs_3_ports_return_box_future_with_a_single_lifetime`** (RS-3): cada método
  de un puerto (`application/ports/{inbound,outbound}`, también en legacy y en
  módulos en línea) devuelve `BoxFuture`, sin `async fn`, con `&self`. Con
  argumentos prestados, un único lifetime en `&'a self`, en cada `&'a T` y en
  el future. Antes lo garantizaban el revisor y el compilador, que acepta
  lifetimes distintos. Un puerto todavía síncrono de una adopción ahora tiene
  su entrada en la línea base. En kumenity: 16 métodos, sin entradas nuevas.

### Filas que cambiaron de mecanismo
- RS-3 (forma de los puertos): de revisor a test.

## 1.0.0-rc.4.6 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.6, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **`err_4_driving_adapters_do_not_write_to_output`** (ERR-4): la capa api y
  `edge/*` (en legacy, `src/infrastructure/http`) no invocan `println!`,
  `eprintln!`, `print!`, `eprint!` ni `dbg!` fuera de los tests: el árbol B lo
  registra el `FaultReporter`. En kumenity suma 2 entradas, los dos
  `unexpected.rs` interinos, que cierra R30.

### Cambiado
- **`err_4_core_does_not_write_to_output` cubre también el kernel** (ERR-4,
  HEX-8): un `println!` en `kernel/` pasaba. Su conjunto de material pasa de
  "archivos de domain y application que compilan sin test" a "archivos del
  kernel, domain y application que compilan sin test": una exención de
  `material-exempt.txt` con el texto viejo se renombra. Las claves de la línea
  base no cambian; en kumenity no suma entradas (`shared/` no escribe).

### Filas que cambiaron de mecanismo
- ERR-4 (la capa api y el borde no escriben en la salida): de revisor a test.
- ERR-4 (el kernel no escribe en la salida): de ninguno a test.

## 1.0.0-rc.4.5 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.5, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **`rs_2_panics_name_the_invariant`** (RS-2): `panic!` y `unreachable!` de
  producción empiezan con `"invariante:"` (o `"pendiente:"`, el brazo del `fold`
  de una variante nueva en el commit del contrato, TDD-1), como `expect`;
  `unreachable!()` sin mensaje también es violación. Es un test nuevo, no un renombre de
  `rs_2_expect_names_the_invariant`: las claves de la línea base no cambian.
  Antes solo lo veía el revisor. En kumenity no suma entradas (su único
  `panic!` está en un test).

### Filas que cambiaron de mecanismo
- RS-2 (mensaje de `panic!` y `unreachable!`): de revisor a test.

## 1.0.0-rc.4.4 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.4, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Lints de la plantilla Rust** (RS-2, ERR-4): `todo`, `unimplemented` y
  `dbg_macro` en `deny`, y `allow-dbg-in-tests` en `clippy.toml`. `todo!` y
  `unimplemented!` quedan prohibidos también en los tests, porque clippy no trae
  `allow-todo-in-tests` (D16 de kumenity).

### Filas que cambiaron de mecanismo
- RS-2 (código sin terminar): de revisión a herramienta (clippy).

## 1.0.0-rc.4.3 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.3, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Separar un contexto legacy en crates** (README del stack, RS-1): los
  helpers `#[cfg(test)]` del dominio que usan los tests de application dejan de
  compilar al separar. La guía pide pasarlos antes de mover, en el lugar, a
  `#[cfg(any(test, feature = "testing"))]` con la feature en domain, que
  application activa en sus `[dev-dependencies]`. Ejemplo verificado sobre una
  copia de la plantilla.

### Corregido
- **Un crate copiado antes de usarlo** (README del stack): entra en `members`,
  y en `[workspace.dependencies]` recién con su primer dependiente. Si no, cargo
  nightly avisa `unused workspace dependency`. La plantilla tenía el mismo
  aviso con `infrastructure-system`, y lo pierde. Además, el commit de una copia
  reformateada por el `rustfmt.toml` del proyecto lo dice.

## 1.0.0-rc.4.2 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.2, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **`sincronizar` sigue el ritual del proyecto** (skill `adoption`): el PR se
  abre si el usuario lo pidió o si §5.1 dice que siempre, como en las rebanadas.
  Agrega `ARCH_REQUIRE_MATERIAL=1` después del llenado y compara con la
  plantilla del tag lo que el proyecto copió fuera de `tools/architecture`
  (`kernel/`, `edge/*`, `infrastructure/*`, lints y formato). En S4 de kumenity
  las dos cosas se hicieron a mano.
- **Exenciones de material: agregar requiere una persona, quitar no** (VER-1):
  la skill, el README del stack y la cabecera de `material-exempt.txt` explican
  la asimetría que el hook ya aplicaba. Quitar una exención endurece la
  verificación, como achicar la línea base.
- **Movimientos sin cambios de contenido** (skill `adoption`): el commit que
  mueve o renombra un archivo no cambia su contenido; solo ajusta rutas en
  otros archivos para compilar.

## 1.0.0-rc.4.1 — 2026-11-30

Plugins: `craft-backend` 1.0.0-rc.4.1, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **El documento de adopción viene partido de serie** (VER-1): la plantilla pasa
  a `templates/backend/adoption/`, con el documento vivo, `archive.md`,
  `costs.md` y un `slices/R<n>.md` por rebanada, que pasa a `archive/` al
  cerrarla. La sesión lee el vivo y su rebanada, y lo cerrado sale del vivo en
  el mismo PR. En kumenity, el documento único pasó el límite de lectura (325
  KB) y cada sesión lo leía por partes.
- **Cierre con costo** (skill `adoption`): la rebanada, la replanificación y la
  sincronización registran su fila con `Tokens: pendiente` y terminan pidiendo
  el `/cost`; la sesión siguiente completa las filas pendientes o pregunta.

## 1.0.0-rc.4 — 2026-11-26

Plugins: `craft-backend` 1.0.0-rc.4 y `craft-web` 1.0.0-rc.1 (sin cambios).

Candidata a 1.0.0. Cierra las fricciones P2 de §6 de la adopción en
kumenity-backend-rust y la de `unexpected()` sin `code` (1.0.0-rc.3.1 a
1.0.0-rc.3.8): imports del núcleo por archivo, `Field` cerrado y folds sin
comodín, driving que ve otros contextos legacy, `Response` vacío en vez de `()`,
`unexpected()` con `code`, el rojo de una variante nueva del contrato,
`Entity`/`Identifier` admitidos y el aviso de `post-edit` en estados
intermedios. Sin cambios de contenido respecto de 1.0.0-rc.3.8.

### Katas
- `main` (1.0.0-rc.3.8) contra `v1.0.0-rc.3` como control intercalado: 3/3 en
  las tres katas en las dos configuraciones. Renombre $0.76 frente a $0.76,
  slug $0.49 frente a $0.53, revisión $0.25 frente a $0.23: rangos solapados en
  las tres, ningún efecto establecido. El revisor detecta las cuatro violaciones
  plantadas en las 6 corridas (`evals/README.md`).

## 1.0.0-rc.3.8 — 2026-11-26

Plugins: `craft-backend` 1.0.0-rc.3.8, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **`post-edit` admite estados intermedios** (VER-1): el hook corre los tests de
  arquitectura tras cada archivo editado, y en un cambio de varios archivos
  avisaba con una violación que el paso siguiente iba a cerrar, como si fuera un
  error del cambio. El mensaje ahora dice que, si un paso siguiente del mismo
  cambio la cierra, el agente siga sin hacer commit: el control de `Stop` solo
  vuelve a correr los tests con cambios Rust sin commit. El mensaje de `Stop`
  dice que un fallo de `tools/architecture` nunca es un rojo intencional.
  Primeros tests de los dos hooks (`PostEdit`, `Stop`).

## 1.0.0-rc.3.7 — 2026-11-26

Plugins: `craft-backend` 1.0.0-rc.3.7, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **`Entity` e `Identifier` son marcadores admitidos** (HEX-8): `MODEL_MARKERS`
  los lista y `kernel/src/model.rs` no los trae, y no quedaba claro si eran un
  resto. La lista es la de los admitidos; la plantilla define solo los que usa.
  Un proyecto que usa `Entity` lo conserva, sin ítems, en vez de borrarlo.

## 1.0.0-rc.3.6 — 2026-11-26

Plugins: `craft-backend` 1.0.0-rc.3.6, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **El rojo de una variante nueva del contrato** (TDD-1): si el test nombra una
  variante o un tipo que no existe, su rojo es de compilación y no prueba nada.
  El contrato entra primero, sin que nada lo produzca y con el brazo del `fold`
  en `pendiente:`; después, el test del endpoint con su traducción y, por
  último, el del handler en rojo por aserción. Ningún commit responde un rechazo
  de negocio con un pánico. Un campo nuevo no sigue esta receta. Un test que
  fija comportamiento existente se ve en rojo por mutación, anotada en el
  commit. En el principio, la skill `tdd`, el README del stack y el revisor
  (TDD-1 y el `pendiente:` de RS-2).

## 1.0.0-rc.3.5 — 2026-11-26

Plugins: `craft-backend` 1.0.0-rc.3.5, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **`unexpected()` admite un `code`** (ERR-4): reporta el `Fault` y devuelve el
  500 genérico como `UnexpectedProblem`, que solo admite `.with_code(…)`. Un
  proyecto que conserva `code` en el Problem Details le agrega el suyo
  (`.with_code(codes::INTERNAL_ERROR)`) sin duplicar `unexpected()` en cada
  contexto, y sigue sin poder agregar un detalle del `Fault`. Incompatible: cada llamada agrega `.into_response()` (el compilador
  las señala; `#[must_use]` avisa si se descarta).

## 1.0.0-rc.3.4 — 2026-11-26

Plugins: `craft-backend` 1.0.0-rc.3.4, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **Un caso de uso sin datos responde un `Response` vacío** (HEX-4): HEX-4 decía
  "su `Response` (si hay payload)", y no quedaba claro si sin datos se respondía
  `()`. La forma canónica es `pub struct {Verb}{Noun}Response;`: agregar un dato
  no cambia la firma. `hex_4_use_case_signatures_are_their_own_contract` cuenta
  `Result<(), …>` como **una** violación que nombra `()`, no dos (el tipo que
  falta y la firma) con "un tipo que no es una ruta". Línea base, misma clave (el
  archivo del puerto entrante): la entrada baja en uno si el `Response` no estaba
  definido junto al handler, o estaba en otro directorio; si ya estaba, el conteo
  queda igual y solo cambia el mensaje. Sincronizar
  (`/craft-backend:adoption sincronizar <tag>`).

## 1.0.0-rc.3.3 — 2026-11-26

Plugins: `craft-backend` 1.0.0-rc.3.3, `craft-web` 1.0.0-rc.1 (sin cambios).

### Cambiado
- **Driving ve otros contextos legacy** (HEX-1): `hex_1_driving_adapters_see_only_use_cases`
  también falla si un adaptador driving nombra el dominio o un puerto saliente
  de otro contexto legacy (`iam::domain::…`). En legacy solo miraba
  `crate::domain`, y el cruce quedaba a cargo de `hex_1_dependencies_*`, que
  cuenta por manifiesto: con la dependencia ya en la línea base, un uso nuevo
  pasaba. Vale desde cualquier `api`, también uno ya separado, y resuelve el
  nombre que el código le da al crate (clave renombrada o `[lib] name`). Un
  proyecto con esos cruces suma violaciones a la entrada del archivo:
  sincronizar (`/craft-backend:adoption sincronizar <tag>`).

## 1.0.0-rc.3.2 — 2026-11-26

Plugins: `craft-backend` 1.0.0-rc.3.2, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Folds sin comodín** (ERR-4, VER-1): `err_4_driving_folds_are_exhaustive`
  falla si un adaptador driving traduce un enum de application o del kernel con
  un comodín (`_`, una variable, `..`, también anidado: `Err(_)`,
  `Failure::Expected(_)`) o con un `if let`, `let … else` o `matches!`. Con
  comodín, una variante nueva caía en una respuesta inventada en vez de no
  compilar.

### Cambiado
- **`Field` cerrado en las hojas** (ERR-2, ERR-4): `Validation` y
  `ContentRejected` nombran el campo con un enum del contexto, no con un
  `&'static str`. El `fold` de la plantilla respondía 400 `INVALID_REQUEST` a un
  campo desconocido, que es un defecto del servidor; ahora no compila. Un campo
  con varios motivos de rechazo lleva el motivo en su variante
  (`Field::Owner(OwnerRejection)`) en vez de una hoja propia. Se borra
  `codes::INVALID_REQUEST`.

## 1.0.0-rc.3.1 — 2026-11-26

Plugins: `craft-backend` 1.0.0-rc.3.1, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Imports del núcleo por archivo** (HEX-2, VER-1): `hex_2_core_imports_only_std_and_the_kernel`
  falla si un archivo de kernel, domain o application nombra un crate externo.
  `hex_2_core_depends_only_on_std_and_the_kernel` cuenta por manifiesto: con el
  paquete ya en la línea base, o declarado en un contexto legacy para otra capa,
  un `use` nuevo pasaba en verde. Así entró `uuid` a un dominio en una adopción.
  Una entrada nueva por archivo (`n` = crates distintos). Un proyecto con
  entradas `hex_2_core_*` de manifiesto suma las de sus archivos al sincronizar.

## 1.0.0-rc.3 — 2026-11-25

Plugins: `craft-backend` 1.0.0-rc.3 y `craft-web` 1.0.0-rc.1 (sin cambios).

Candidata a 1.0.0. Cierra las fricciones de §6 de la adopción en
kumenity-backend-rust (1.0.0-rc.2.1 a 1.0.0-rc.2.8): exenciones de material,
falla por operación y orden de commits de una firma falible, baterías con
puertos síncronos, volcado de la línea base, `infrastructure-uuid` y seis
reglas nuevas de `tools/architecture`. Sin cambios de contenido respecto de
1.0.0-rc.2.8.

### Katas
- `main` (1.0.0-rc.2.8) contra `v1.0.0-rc.2` como control intercalado: 3/3 en
  las tres katas en las dos configuraciones. Renombre $0.73 frente a $0.77,
  revisión $0.24 frente a $0.27: rangos solapados. Slug $0.50 frente a $0.54,
  sin solapar: `main` más barato, sin atribuirlo a un cambio. El revisor
  detecta las cuatro violaciones plantadas en las 6 corridas
  (`evals/README.md`).

## 1.0.0-rc.2.8 — 2026-11-25

Plugins: `craft-backend` 1.0.0-rc.2.8, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Marcadores sin ítems** (HEX-8): `hex_8_model_markers_have_no_items` falla
  si un marcador de modelo del kernel declara métodos, tipos o constantes
  asociados, también en un módulo en línea, o si exige una capacidad como
  supertrait.
- **`expect` con su invariante** (RS-2): `rs_2_expect_names_the_invariant`
  falla si un `expect` o `expect_err` de producción (kernel, contextos, `edge`,
  infraestructura compartida y `apps`) no empieza con `"invariante:"`. También
  admite `"pendiente:"`, la forma transitoria de TDD-1. El revisor lo acepta
  solo en el commit que vuelve falible la firma, y lo reporta si llega al final
  del rango.

### Cambiado
- **`AggregateRoot` del kernel de la plantilla queda vacío** (HEX-8): pierde
  `type Id` y `fn id`, que nada usaba de forma genérica. `Community` conserva
  su `id()` propio. Un proyecto que copió el kernel con esos ítems ve una
  entrada nueva al sincronizar.
- **Contextos legacy:** un `src/infrastructure/http.rs` (archivo) se lee solo
  como Api, como el directorio. Antes caía también en Infrastructure.


## 1.0.0-rc.2.7 — 2026-11-25

Plugins: `craft-backend` 1.0.0-rc.2.7, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Imports de los adaptadores driving** (HEX-1):
  `hex_1_driving_adapters_see_only_use_cases` falla si `api` (o
  `infrastructure/http` en legacy) nombra el dominio o un puerto saliente, en
  un `use` o en una ruta del código. En legacy, Cargo no lo impedía.
- **Tipos de los puertos salientes en `dtos/`** (HEX-6):
  `hex_6_outbound_port_types_live_in_dtos` falla si la firma de un puerto
  saliente usa un tipo de `application` definido fuera de
  `ports/outbound/dtos/`.

## 1.0.0-rc.2.6 — 2026-11-25

Plugins: `craft-backend` 1.0.0-rc.2.6, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Firma de los puertos entrantes** (HEX-4, ERR-2):
  `hex_4_use_case_signatures_are_their_own_contract` exige que `execute`
  reciba un solo `{Verb}{Noun}Command` o `{Verb}{Noun}Query` y devuelva
  `Result<{Verb}{Noun}Response, Failure<{Verb}{Noun}Error>>` (o `Fault` sin
  árbol A), con los tres tipos definidos junto al handler. Falla con un segundo
  argumento (la identidad va en el comando) y con un error compartido entre
  casos.
- **El dominio del kernel es dominio en los contratos** (HEX-4): un `Command`,
  `Response` o puerto entrante que expone `kernel::domain::…` (en legacy,
  `shared::domain::…`) es una violación de
  `hex_4_use_case_contracts_do_not_expose_domain_types`.
- Proyectos adoptados: las dos reglas pueden agregar entradas a la línea base
  al sincronizar.

## 1.0.0-rc.2.5 — 2026-11-25

Plugins: `craft-backend` 1.0.0-rc.2.5, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Crate `infrastructure-uuid`** (HEX-8): `UuidIdGeneratorAdapter` sale de
  `communities-infrastructure`, con sus primeros tests (UUID v4, sin
  repetidos), y `uuid` deja de ser dependencia del contexto. Un segundo
  contexto que genere ids usa el mismo adaptador.
- **Test `hex_8_capability_adapters_are_shared_infrastructure`** (HEX-8): una
  implementación de producción de `Clock`, `IdGenerator` o `FaultReporter`
  dentro de un contexto es una violación (también en legacy, y con un alias
  del import). Los dobles de test no cuentan. Proyectos adoptados: puede
  agregar entradas a la línea base al sincronizar, y un proyecto sin
  adaptadores de capacidades deja vacío su conjunto de material (con
  `ARCH_REQUIRE_MATERIAL=1`, una exención en `material-exempt.txt` hasta el
  primero).

## 1.0.0-rc.2.4 — 2026-11-25

Plugins: `craft-backend` 1.0.0-rc.2.4, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **`ARCH_BASELINE_PRINT=1`** (VER-1): cada test de arquitectura imprime las
  entradas de `baseline.txt` que tolerarían lo que encontró, con el conteo. El
  llenado inicial y `sincronizar` ya no pasan el informe a mano, y piden
  `--no-fail-fast`: sin él, el informe se corta en el primer binario que falla.
  La variable no cambia el resultado del test. Las entradas van a un temporal
  y se agregan con Write, para que el hook `pre-edit` las vea.

### Cambiado
- **Claves de dependencias de `[target.'cfg(…)'.*]` sin espacios** (VER-1):
  `ruta/Cargo.toml#target.'cfg(target_os = "linux")'.dependencies.x` pasa a
  `ruta/Cargo.toml#target.'cfg(target_os="linux")'.dependencies.x`. Con
  espacios, la línea base la cortaba y nunca la toleraba. Solo afecta a
  proyectos con entradas de ese tipo: si las tienen, sincronizar
  (`/craft-backend:adoption sincronizar <tag>`).

## 1.0.0-rc.2.3 — 2026-11-25

Plugins: `craft-backend` 1.0.0-rc.2.3, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Baterías de contrato con el puerto todavía síncrono** (TDD-2, RS-3): en
  una adopción, la batería nace con su forma final (`async fn` y la macro con
  `run: block_on`, con `#![expect(clippy::unused_async)]`). Al pasar el puerto a
  `BoxFuture` se agregan los `.await` y se borra el `expect`. La macro y las
  invocaciones del doble y de los adaptadores en memoria no cambian. Los
  adaptadores con E/S pasan su `run` a un runtime real.

## 1.0.0-rc.2.2 — 2026-11-25

Plugins: `craft-backend` 1.0.0-rc.2.2, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Falla por operación en los dobles** (TDD-2): `FakeCommunityAdapter`
  conserva `failing()` y gana `failing_on(CommunityOperation)`, que hace
  fallar una sola operación mientras las demás cumplen el contrato.
  `SpyCommunityEventAdapter::failing()` cubre `publish`. Con `failing()` solo,
  el `?` de `save` y el de `publish` del handler de la plantilla no tenían test.
- **Una prueba de falla por cada llamada a un puerto que puede fallar**
  (TDD-2), en handlers, suscriptores y workflows: en el principio, la skill
  `tdd` y el revisor. `failing_on` hace falta cuando el caso de uso llama a más
  de una operación del puerto.
- **Orden de los commits cuando una firma pasa a ser falible** (TDD-1, ERR-1):
  el commit de la firma falla fuerte con el error (`.expect("pendiente: …")`),
  nunca lo descarta, y el `?` llega en el siguiente, con su test en rojo contra
  el commit padre. ERR-1 lo admite como única forma transitoria de no
  propagar.

## 1.0.0-rc.2.1 — 2026-11-25

Plugins: `craft-backend` 1.0.0-rc.2.1, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- **Exenciones de material** (VER-1): `tools/architecture/material-exempt.txt`
  exime de `ARCH_REQUIRE_MATERIAL=1` un conjunto que en una adopción queda
  vacío para siempre (sin eventos, puertos sin errores declarados), con motivo
  obligatorio. Solo se achica: si el conjunto deja de estar vacío, el test pide
  borrarla. El hook `pre-edit` bloquea al agente cualquier exención nueva,
  también con el trinquete abierto.

## 1.0.0-rc.2 — 2026-11-23

Plugins: `craft-backend` 1.0.0-rc.2 y `craft-web` 1.0.0-rc.1 (sin cambios).

Fricciones de la primera sincronización de un proyecto adoptado
(kumenity-backend-rust) con `v1.0.0-rc.1`.

### Agregado
- **`/craft-backend:adoption sincronizar <tag>`** (VER-1): procedimiento para
  volver a llenar la línea base cuando una versión cambia sus claves, en un PR
  propio sin cambios de código. `compare_baseline.py` agrupa lo viejo frente a
  lo nuevo (claves normalizadas sin `#sección.paquete`) y sale con 1 si algo
  desaparece o baja: puede ser un cierre en falso.
- **Hook `SessionStart`** (VER-1): con `CRAFT_BACKEND_BASELINE_INIT=1`, avisa al
  usuario y al agente que la sesión tiene el trinquete abierto.
- **Job `rust-nightly`** en el CI del harness, semanal y a mano: clippy de la
  plantilla con el último nightly, para lo que los proyectos con un nightly
  fijado ven antes que stable.
- **"Ritual de rebanada"** en §5.1 de la plantilla de adopción: commits, PR
  siempre o a pedido y limpieza propios del proyecto. La skill lo lee de ahí.

### Cambiado
- **La línea base se vuelve a llenar al sincronizar** (VER-1): ya no "una sola
  vez". Proyectos adoptados antes de 0.17.0 (`ruta/Cargo.toml` pasó a
  `ruta/Cargo.toml#sección.paquete`) o de 0.18.0 (en legacy, `n` cuenta las
  capas virtuales que ven la dependencia) tienen que sincronizar.
- **`CRAFT_BACKEND_BASELINE_INIT` se lee al abrir la sesión**: la skill, el
  README del stack y el mensaje del hook lo dicen, piden comprobarla antes de
  vaciar la línea base y cómo reabrir (`… claude --continue`).

### Corregido
- **`legacy.rs` pasa clippy en nightly** (`unnecessary_to_owned` desde
  nightly-2026-11-19): una copia tal cual de `tools/architecture` rompía el CI
  de un proyecto con nightly. El CI usaba stable 1.100, que no lo detecta.

### Katas
- `main` (1.0.0-rc.2) contra `v1.0.0-rc.1` como control intercalado: 3/3 en las
  tres katas en las dos configuraciones. Renombre $0.72 frente a $0.72, slug
  $0.49 frente a $0.45, revisión $0.27 frente a $0.32. Los rangos se solapan en
  las tres: ningún efecto establecido (`evals/README.md`).

## 1.0.0-rc.1 — 2026-11-22

Plugins: `craft-backend` 1.0.0-rc.1 y `craft-web` 1.0.0-rc.1.

Candidata a 1.0.0. Cierra el encargo de huecos de la primera adopción real
(0.16.0 a 0.22.0): dependencias renombradas y herencia del workspace,
trinquete oficial con conteos, modo legacy, `Clock`, cadena de `source()`,
skill `adoption` con su hook, asincronía en el dominio, redirecciones y tokens
de `@theme` verificados. Sin cambios de contenido respecto de 0.22.0.

### Katas
- `main` (0.22.0) contra 0.20.0 como control (`--harness-ref 63dfe77`):
  3/3 en las tres katas en las dos configuraciones. Renombre $0.68 frente a
  $0.70, slug $0.47 frente a $0.50, revisión $0.25 frente a $0.20. Los rangos
  se solapan en las tres: ningún efecto establecido. La configuración `main`
  se cayó en un setup y se retomó fuera de la ventana del control
  (`evals/README.md`).

## 0.22.0 — 2026-11-22

Plugins: `craft-backend` 0.18.0 (sin cambios) y `craft-web` 0.6.0.

### Agregado
- **Redirección de ejemplo** (WEB-2): `REDIRECTS` estaba vacío, así que el test
  unitario y el e2e recorrían un conjunto vacío. La plantilla trae
  `/nosotros/` → `/sobre/`, y con `WEB_REQUIRE_MATERIAL=1` (CI del harness) un
  `REDIRECTS` vacío falla. Un test nuevo exige que la ruta vieja ya no exista
  (ni en `ROUTES`, ni como página, ni como artículo), y el checklist de entrega
  pide borrar el ejemplo.
- **Tokens de `@theme`** (AS-2): `theme.test.ts` rechaza colores y tipografías
  fuera de `@theme` en las clases (valores arbitrarios, paleta por defecto) y
  colores escritos a mano en CSS. Encontró `bg-white` en el formulario y
  `color: white` en `.button`: ahora salen de `surface` y `on-brand`, con el
  mismo color. Conoce la sintaxis de Tailwind 4 (paleta instalada, `!` al final,
  opacidades y variables arbitrarias, grupos con nombre) y revisa los `<style>`
  de los `.astro` y las líneas `@apply`.

### Filas que cambiaron de mecanismo
- WEB-2 (las redirecciones responden 301): de `pendiente` a `test`.
- AS-2 (los tokens viven en `@theme`): de `pendiente` a `test`.

## 0.21.0 — 2026-11-22

Plugins: `craft-backend` 0.18.0 y `craft-web` 0.5.0 (sin cambios).

### Agregado
- **Asincronía propia en el dominio** (HEX-3): `hex_3_domain_declares_no_asynchrony`
  detecta en `domain` `async fn`, bloques y closures `async`, `.await`, los
  módulos `std::future`/`std::task` (también en un `use`), `Future` y `AsyncFn*`,
  incluso dentro de macros y de `#[cfg(test)]`. Un tipo propio llamado `Future`
  no cuenta. Antes solo se detectaban las primitivas del kernel (`BoxFuture`).
  Criterio: el dominio es síncrono, y la asincronía vive en los puertos (RS-3).

### Filas que cambiaron de mecanismo
- HEX-3 (asincronía propia): de `pendiente` a `test`.

## 0.20.0 — 2026-11-22

Plugins: `craft-backend` 0.17.0 y `craft-web` 0.5.0 (sin cambios).

### Agregado
- **Skill `adoption`**: auditoría inicial, documento de estado con su
  plantilla (`templates/backend/adoption.md`: inventario con IDs estables, plan
  de rebanadas, decisiones, fricciones y tokens) y el ritual de cada rebanada,
  con la regla de ramas (cada una sale de `main`, sin PRs apilados). Viene de
  una adopción real.
- **Hook `PreToolUse`** (VER-1): bloquea una edición que agrande `baseline.txt`.
  `CRAFT_BACKEND_BASELINE_INIT=1` permite el llenado inicial.

- **`run_evals.py run --harness-ref REF`**: carga los plugins de la kata desde
  otro commit, para correr una versión anterior como control intercalado.

### Filas que cambiaron de mecanismo
- VER-1 (una edición del agente no agranda la línea base): de `pendiente` a
  `herramienta`. Las ediciones por shell o a mano siguen `pendiente`.

### Katas
- Contra `main` como control intercalado (`--harness-ref`), Sonnet implementa
  y Opus revisa: 3/3 en las tres katas en las dos configuraciones. Renombre
  $0.70 frente a $0.75; slug $0.51 frente a $0.44; revisión $0.30 frente a
  $0.23. Los rangos del renombre y la revisión no se solapan, en direcciones
  opuestas y sin mecanismo en el diff (`evals/README.md`). La skill no se
  cargó en ninguna corrida.

## 0.19.0 — 2026-11-20

Plugins: `craft-backend` 0.16.0 y `craft-web` 0.5.0 (sin cambios).

### Agregado
- **`Clock` en el kernel** (HEX-8): estaba en la lista cerrada de capacidades y
  en la skill, pero la plantilla no lo definía. Ahora trae el trait y
  `SystemClockAdapter` en el crate nuevo `infrastructure-system`, sin cablear
  hasta que un contexto lo use.
- **`rustfmt.toml`** en la plantilla, y qué hacer si el proyecto tiene otro.

### Corregido
- **`StderrFaultReporterAdapter` registra la cadena de `source()`** (ERR-4):
  imprimía el `Debug` del error de primer nivel, que no siempre muestra su
  causa.

## 0.18.0 — 2026-11-20

Plugins: `craft-backend` 0.15.0 y `craft-web` 0.5.0 (sin cambios).

### Agregado
- **Modo legacy en los tests de arquitectura** (HEX-1, HEX-2, HEX-4): para
  adoptar el harness en un proyecto con un crate por contexto. Cada módulo de
  capa es una capa virtual, y `shared/` es el kernel si no hay `kernel/`. Antes
  los contextos legacy se ignoraban. Viene de una adopción real, con la
  instrucción de borrarlo cuando no quede legacy.
- **HEX-4 en legacy**: `crate::domain` cuenta como el dominio. Sin esto, el test
  de contratos no revisaba ningún contrato de un contexto legacy.
- **`tests/` de los crates**: se documenta qué reglas los leen y por qué las
  demás no.

## 0.17.0 — 2026-11-20

Plugins: `craft-backend` 0.14.0 y `craft-web` 0.5.0 (sin cambios).

### Agregado
- **Trinquete oficial** (VER-1): la plantilla trae `tools/architecture/baseline.txt`
  (`<test> <clave> [n]`) y `assert_no_violations(id, …)` tolera solo lo que
  lista, que solo se achica. Viene de una adopción real. Una entrada por
  manifiesto o por archivo toleraba cualquier violación nueva en él: ahora las
  dependencias llevan sección y paquete (`#dev-dependencies.tokio`) y cada clave
  lleva su conteo. `ver_1_baseline_ids_match_tests` exige que los ids sean los
  nombres de los tests.
- **Pista de movimiento**: si un test ve a la vez una violación nueva y una
  entrada que ya no viola, sugiere corregir en el lugar y después mover. Se
  descartó un comando para mover entradas: el método lo vuelve innecesario.

### Cambiado
- El mensaje del hook `PostToolUse` dice que la única edición permitida en
  `baseline.txt` es borrar las líneas que el test pide borrar. Todo el informe
  del trinquete le llega al agente.

### Filas que cambiaron de mecanismo
- VER-1 (trinquete y sus ids): de sin regla a `test`.
- VER-1 (nadie agrega líneas a la línea base): de sin regla a `pendiente`.

## 0.16.0 — 2026-11-20

Plugins: `craft-backend` 0.13.0 y `craft-web` 0.5.0 (sin cambios).

### Agregado
- **Herencia del workspace** (RS-1): `rs_1_dependencies_inherit_from_the_workspace`
  exige `workspace = true` en cada dependencia de cada miembro de
  `[workspace] members`. Antes, un crate
  nuevo podía fijar su propia versión sin que nada fallara (hallazgo del revisor
  en la adopción de un proyecto).

### Corregido
- **Renombres y dependencias por target** (HEX-1, HEX-2): los tests leían solo la
  clave de la dependencia. `foo = { package = "axum" }`, local o en la raíz,
  pasaba `hex_2_server_frameworks_*` en infrastructure. Tampoco se leía
  `[target.'cfg(…)'.*]`.

### Filas que cambiaron de mecanismo
- RS-1 (herencia del workspace): de sin regla a `test`.

## 0.15.0 — 2026-11-19

Plugins: `craft-backend` 0.12.0 y `craft-web` 0.5.0 (sin cambios).

### Agregado
- **Dobles de puertos entrantes** (TDD-2): un doble de un `UseCase` o de un
  `EventSubscriber` se llama `{Fake|Fixed|Stub|Spy}{Puerto}`, sin `Adapter`
  (`StubCreateCommunityUseCase`, `SpyVerifyAccessTokenUseCase`). Lo verifica
  `tdd_2_inbound_doubles_are_named_by_prefix_and_port`. La plantilla renombra
  sus dos `StubUseCase`; el de `iam` era un `Spy`. Un `Fake` puede exponer lo
  que recibió. Viene de la revisión cruzada de las katas de 0.14.

### Filas que cambiaron de mecanismo
- TDD-2 (nombre de los dobles de puertos entrantes): de sin regla a `test`.

### Katas
- Línea base nueva de 0.14 (Sonnet implementa y Opus revisa como subagente),
  sin comparación con 0.11.0 porque cambiaron las reglas y la plantilla:
  - `rust-rename-community`: 3/3, $0.68, 60 turnos.
  - `rust-community-by-slug`: 3/3, $0.42, 49 turnos.
  - `review-planted-subagent`: 3/3, $0.25, con las 4 violaciones plantadas.
  - Revisión cruzada: 3/3 y 3/3, por $0.56 y $0.47. 11 hallazgos válidos
    (10 por el hueco de TDD-2) y 2 falsos positivos (`evals/README.md`).

## 0.14.1 — 2026-11-19

Plugins: `craft-backend` 0.11.0 y `craft-web` 0.5.0 (sin cambios).

### Corregido
- **`planted.diff` no aplicaba sobre la plantilla de 0.14.0**
  (`review-planted`, `review-planted-subagent`): el `use` del handler cambió
  con los eventos. Se regeneró con las mismas líneas agregadas y quitadas.
  Un test nuevo del runner comprueba que cada diff plantado aplique sobre su
  plantilla, en un repo nuevo. Dentro de un subdirectorio, `git apply --check`
  daba un falso verde.

## 0.14.0 — 2026-11-19

Plugins: `craft-backend` 0.11.0 y `craft-web` 0.5.0. `craft-backend` suma reglas
de kumenity y de un proyecto Java de referencia: eventos de dominio y sus
suscriptores, workflows, `UnitOfWork`, servicios de dominio, autenticación con
`iam` y criterios de error.

### Agregado
- **Eventos de dominio** (HEX-7, HEX-8): la transición del agregado registra el
  evento; el handler los toma, guarda sin eventos y publica por
  `{Concepto}EventPublisher`, con el despachador en infraestructura. Viene de un
  proyecto Java de referencia. La plantilla lo implementa en `communities`
  (`Created`, `Renamed`), y `kernel` declara
  `DomainEvent`. Cierra la decisión abierta sobre la publicación.
- **Suscriptores de eventos** (HEX-4): segundo tipo de puerto entrante,
  `{Concepto}EventSubscriber`, con solo `on`. Lo invoca el despachador de
  infraestructura y puede recibir el evento de dominio. Las reacciones son
  `{Verb}{Noun}Subscriber`, en `application/subscribers/`. En la plantilla,
  `InProcessCommunityEventAdapter` reemplaza al NoOp y
  `RecordCommunityHistorySubscriber` registra el historial.
- **Workflows** (HEX-4, ERR-1): pasos que comparten varios handlers, como
  `{Verb}{Noun}Workflow` en `application/workflows/`, con un error cerrado de
  hojas compartidas. No es caso de uso, y `api` nunca lo ve. Lo verifica
  `hex_4_workflows_are_internal_to_application`, y ERR-1 cubre sus errores.
- **Rol `Publisher` y puerto `UnitOfWork`** (HEX-5): `Publisher` despacha eventos
  de dominio dentro del proceso. `UnitOfWork` es la frontera transaccional que
  declara `application`, y es el único puerto con nombre propio (sin sufijo de
  rol). Sus adaptadores son `{Tecnología}UnitOfWorkAdapter`.
- **Autenticación real en la plantilla Rust** (HEX-1, ERR-3): contexto `iam`
  mínimo con `VerifyAccessTokenUseCase`, el puerto `AccessTokenService`,
  `JwtAccessTokenAdapter` (HS256) y el middleware `IamApi::protect`. Reemplaza
  el `authenticate` de ejemplo, que confiaba en `x-account-id`. En kumenity, el
  `TokenVerifier` vivía en `shared`, que ven todos los contextos.
- **Composition root por contexto** (`stacks/rust`): `config.rs` (`JWT_SECRET`
  obligatorio, sin `Debug`) y `contexts/{ctx}.rs`, que devuelve el `{Ctx}Api`.
  Lo toma de los `containers/` de kumenity.
- **Servicios de dominio** (HEX-7, HEX-5): una regla que no es de un solo
  agregado vive en `domain`, sin estado ni E/S, y se nombra por la regla
  (`PasswordPolicy`). Cierra la decisión abierta sobre `Service`: solo es un rol
  de puerto saliente, y `hex_7_service_suffix_is_only_an_outbound_role` lo
  impide en `domain` y `application`. Viene de kumenity (`PasswordPolicy`).
- **Crear o reconstituir un agregado** (HEX-7): dos vías con nombre. `create`
  aplica el estado inicial, las reglas de alta y el evento inicial; `restore`
  acepta cualquier estado y no emite eventos. En Rust son funciones asociadas.
  Un `{Agregado}Factory` solo hace falta si el constructor del lenguaje es
  público, como en los `record` de Java. El id viene de `IdGenerator`.

### Cambiado
- **Corte de ERR-2:** si el caso de uso persiste un estado de negocio y
  responde con éxito, no es error; es una hoja solo si aborta.
- **Éxito degradado** (ERR-3): un colaborador llamado después de confirmar el
  estado no revierte el caso de uso. Su error queda registrado en el estado.
- **Registro de negocio** (ERR-4): el resultado de negocio que el producto
  necesita registrar va por un puerto saliente `{Concepto}LogService`. El
  `FaultReporter` sigue siendo solo del manejador global.
- **Aceptación de las katas Rust:** firma un JWT y arranca el servidor con
  `JWT_SECRET`, en lugar de enviar `x-account-id`. Las katas no se corrieron
  aún: la plantilla creció con `iam`, así que su costo no es comparable con las
  mediciones anteriores.

### Filas que cambiaron de mecanismo
- HEX-4 (workflows): de sin regla a `test`.
- HEX-4 (suscriptores de eventos): de sin regla a `test`.
- HEX-7 (nombre de los servicios de dominio): de sin verificar a `test`.
- HEX-1 (autenticación sin dependencias entre contextos): de sin regla a
  `test`, con `hex_1_dependencies_point_inward`.

### Corregido
- **ERR-1 clasificaba como error de puerto el contrato de una query** (ERR-1):
  el `Failure<E>` de `ports/inbound` registraba `{Verb}{Noun}Error` como error
  de puerto, porque `ports/` se recorre antes que `queries/`. Con solo queries,
  `ARCH_REQUIRE_MATERIAL=1` fallaría por 0 contratos. Ahora solo cuenta
  `ports/outbound`.
- **`DomainEvent` es un marcador del kernel** (HEX-8): el texto admitía
  "marcadores de error y de evento", pero `hex_8_*` rechazaba todo trait fuera
  de `ValueObject`, `Entity`, `AggregateRoot` e `Identifier`. Se agrega
  `DomainEvent` a la lista. Los marcadores de error (`DomainError`,
  `ApplicationError`) solo van si el lenguaje los necesita: en Java, para sellar
  jerarquías entre módulos, como en un proyecto Java de referencia; en Rust no hacen falta, porque el
  `enum` del contrato ya cierra la jerarquía.

## 0.13.0 — 2026-11-13

Plugins: `craft-backend` 0.10.0 y `craft-web` 0.5.0, porque cambia el formato del
reporte de sus revisores y `architecture-reviewer` fija su modelo.

### Cambiado
- **Formato estricto de los revisores** (`architecture-reviewer`, `site-auditor`):
  una línea `ID | ruta:línea | descripción` por hallazgo y un ID por línea. Los
  hallazgos agrupados sin ruta hacían fallar la detección con los dos modelos.
- **`architecture-reviewer` fija `model: claude-opus-5-5`**: la medición
  respalda a Opus como revisor y, sin la fijación, el flujo "Sonnet implementa,
  Opus revisa" corría el revisor en Sonnet. La regla de `CLAUDE.md` vale ahora
  en cualquier dirección.
- **El composition root no lleva test unitario propio** (TDD-1): lo cubren los
  tests de endpoint. El revisor lo marcaba como falso positivo.
- **Semántica de los prefijos de dobles** (TDD-2): el revisor comprueba que
  `Fake`, `Fixed`, `Stub` y `Spy` dicen lo que hace el doble.

### Filas que cambiaron de mecanismo
- TDD-2 (semántica de los prefijos de dobles): de `test` (solo el prefijo) a
  `revisor:architecture-reviewer`.

### Agregado
- **Sección "Modelos" en el README**: implementar con Sonnet y revisar con
  Opus, con el costo combinado.
- **Métricas de peticiones y de resultados por herramienta** en las katas:
  `num_turns` no cuenta peticiones a la API.
- **Katas de subagente** (`subagent`, `--subagent-model`): el subagente con sus
  skills y su `model:` en una copia del plugin (`--plugin-dir`), con los modelos
  intercalados. `--agent` no precarga las skills.
- **`run_evals.py review`** y `diff.patch` por corrida: revisión cruzada del
  diff final de cada corrida.

### Katas
Todo con controles intercalados en la misma ventana:
- `review-planted-subagent`: Opus 4/4 en 3/3 corridas, 0 hallazgos en contra,
  $0.22. Sonnet 4/4 en 1/3, 7 en contra, $0.05.
- `review-planted-subagent` con la sesión en Sonnet y el revisor fijado: el
  subagente corrió en Opus, aceptación 1/1, $0.29.
- Revisión cruzada de `rust-rename-community`: válidos por corrida, diffs de
  Opus 1/0/0 y de Sonnet 0/0/0. "Sonnet implementa, Opus revisa" cuesta $1.13,
  contra $1.49.
- Mapa del proyecto en la plantilla Rust: medido y revertido. El renombre subió
  a $1.68–2.09 porque la sesión invocó al revisor (es un cambio de flujo).
- Las mediciones del revisor con `--agent` (`review-planted`) quedan solo como
  referencia: corrieron sin skills.

## 0.12.0 — 2026-11-13

Plugins sin cambios: `craft-backend` 0.9.0 y `craft-web` 0.4.0. Esta versión publica
solo herramientas del harness. Es la primera con el formato breve (ver `CLAUDE.md`).

### Agregado
- **Katas con medición de consumo** (`evals/`, `scripts/run_evals.py`; VER-1):
  corrección y consumo con sesiones reales, aceptación oculta y 3 corridas por
  configuración. No corren en CI.
- **Kata de revisión** (`review-planted`; HEX-7, ERR-2, RS-2, TDD-1): un diff en
  verde con cuatro violaciones que solo un revisor ve, para medir el modelo de
  `architecture-reviewer`.
- **`CLAUDE.md`** del harness: el procedimiento de un cambio, la metodología de
  las katas y este formato de CHANGELOG. **`CLAUDE-MD-SIZE`** lo limita a 800
  palabras.

### Katas
Línea base con Opus 5.5 y Claude Code 2.1.316: 12/12 en aceptación.
`rust-rename-community` $1.36, `rust-community-by-slug` $1.17,
`astro-services-page` $0.42 y `review-planted` $0.28 (medianas).
- Sonnet 5.5 en la sesión principal: renombre 3/3 a $0.58 y Astro 3/3 a $0.15.
- Sonnet como revisor: 2/3; Opus: 5/6. No se fija `model:` en ningún subagente.
- El índice de ejemplos se midió y se revirtió: coincidió con +10 % de costo en
  `rust-rename-community`, con rangos que no se solapan, y se está investigando.
  Detalle en `evals/README.md`.

## 0.11.0 — 2026-11-12

Plugins: `craft-backend` 0.9.0 y `craft-web` 0.4.0, porque cambian sus
subagentes. El inventario de verificación es un documento vivo que el
verificador comprueba, sin la categoría "sin revisor", y `astro-e2e` corre
cuando cambia su propia definición.

### Agregado
- `core/verification.md`: el inventario de verificación pasa a ser un
  documento vivo y verificado. Una tabla `ID | Aspecto | Mecanismo | Detalle`,
  con varias filas por ID cuando cada aspecto se verifica distinto. Los
  mecanismos son una lista cerrada: `test`, `herramienta`,
  `revisor:<agente>` y `pendiente`. No existe "sin revisor". Lo enlazan el
  README y VER-1. El CHANGELOG deja de copiar el inventario: cada versión
  registra solo las filas que cambiaron de mecanismo.
- `scripts/check_harness.py`, comprobaciones del inventario (solo si existe
  `core/verification.md`; VER-1 lo enlaza, así que borrarlo es un `MD-LINK`):
  - `VERIF-MISSING-ID`: un ID definido en `core/principles/` o en una guía de
    stack sin ninguna fila. Se reporta en la definición.
  - `VERIF-UNKNOWN-ID`: una fila con un ID que no existe (también da
    `ID-UNDEFINED`, porque es una cita).
  - `VERIF-BAD-MECHANISM`: un mecanismo fuera de la lista, `revisor:` sin
    agente, o una `herramienta` o un `pendiente` sin detalle.
  - `VERIF-REVIEWER`: el agente no existe en `plugins/*/agents/` o su archivo
    no menciona el ID.
  - `MISSING-TEST`: una fila `test` que no cita ningún test o cita uno que no
    existe. El inventario sale de la búsqueda por secciones "Verificación"
    para no reportar dos veces.
  - Rojo primero con un fixture por código. En el repo real, cada inyección
    falla con su código: borrar la fila de HEX-7, `sin-revisor` en AS-3,
    `revisor:architecture-reviewer` en AS-3, un test renombrado en una fila
    `test` y borrar el archivo.
- `architecture-reviewer`: ERR-2, un test por variante admitida (por cada
  variante de `{Verb}{Noun}Error`, un test del handler que la produce y uno
  del endpoint que la traduce), y RS-2 (`panic!` y `expect` solo para
  invariantes). Nombra cada HEX que revisa. Al crear el inventario,
  `VERIF-REVIEWER` encontró que el archivo no mencionaba RS-2, que le estaba
  asignado desde 0.8.0.
- `site-auditor`: AS-3, identificadores en inglés y lo visible en el idioma
  del cliente. Los comentarios y los nombres de test no son código: la propia
  plantilla los escribe en español.

### Cambiado
- CI del harness: el filtro `astro-changes` compara también
  `.github/workflows/harness.yml`. Un cambio que solo toca la definición de
  `astro-e2e` lo corre. Simulado con el historial: `5b4879e` contra su padre da
  `changed=false` con el filtro viejo y `true` con el nuevo, y un commit que
  solo toca el CHANGELOG sigue en `false`.
  - El push de `5b4879e` no se saltó `astro-e2e`: fue un fast-forward de todo
    el pull request #3, y el diff contra el `main` anterior incluía
    `stacks/astro`. Lighthouse corrió y pasó en ese push y en el pull request.
    El hueco era real para un cambio aislado del workflow.
  - Los jobs `consistency`, `rust` y `astro` no tienen filtro de rutas:
    corren en todo pull request y en todo push a `main`, y solo se saltan la
    ejecución semanal, que es de `astro-e2e`.

### Filas que cambiaron de mecanismo
Respecto del inventario de 0.9.0:
- ERR-2 (un test por variante): de "sin revisor" a
  `revisor:architecture-reviewer`.
- AS-3: de "sin revisor" a `revisor:site-auditor`.
- ERR-3 (un caso por variante): de "automatizable sin test" a `herramienta`
  desde 0.10.0. El compilador lo garantiza con `scenario_of` y los campos
  obligatorios de `moderation_gateway_contract!`. Sus casos los genera una
  macro, así que `MISSING-TEST` no puede citarlos, y lo mismo vale para la
  batería de TDD-2.
- WEB-2 (redirecciones): de cubierta a `pendiente`. `REDIRECTS` está vacío en
  la plantilla y sus tests recorren un conjunto vacío.
- AS-1 (`herramienta`) y AS-2 (`test`, y `pendiente` para los tokens en
  `@theme`): no estaban en el inventario.
- Desaparece la categoría "Configuradas sin verificar": WEB-5 es
  `herramienta` (Lighthouse CI en `astro-e2e`).

## 0.10.0 — 2026-11-12

Plugins: `craft-backend` 0.8.0; `craft-web` sigue en 0.3.0. La cobertura de la
plantilla Rust es real: un puerto con payloads y error declarado da material a
HEX-6, a ERR-1 en los puertos y a la batería con escenario de ERR-3; los tests
de arquitectura informan su material y, en el CI del harness, no pasan en
vacío; y todos los adaptadores y dobles siguen HEX-5. Regla nueva en TDD-2 y
HEX-5: lista cerrada de prefijos de dobles, prohibida en producción.

### Agregado
- Plantilla Rust, puerto `ModerationGateway` (ERR-3, HEX-6): el primero con
  payloads y error declarado. `CreateCommunity` le pide revisar el nombre
  después de los value objects y del conflicto de slug, y antes de guardar: lo
  local y barato va primero. Payloads en
  `ports/outbound/dtos/moderation_payloads.rs`: `ReviewContentRequest`,
  `ModerationVerdict` (`Approved` o `Rejected { reason }`) y `ModerationError`
  (`Unavailable`). Un rechazo es éxito del puerto. El handler lo traduce a la
  hoja nueva `ContentRejected`, y `Unavailable` a la hoja nueva
  `DependencyUnavailable`. `api` responde 422 y 502 con Problem Details
  (`Problem::content_rejected`, `Problem::dependency_unavailable` en
  `edge/http`, y códigos `COMMUNITIES_CONTENT_REJECTED` y
  `COMMUNITIES_DEPENDENCY_UNAVAILABLE`). El 502 no se reporta como `Fault`:
  es árbol A.
  - Adaptadores: `NoOpModerationAdapter` en infraestructura (aprueba todo, y
    es el que cablea `apps/server`) y `FakeModerationAdapter` en
    `application::testing`, con escenario y registro de lo revisado.
  - Batería `moderation_gateway_contract!` con escenario
    (`impl Fn(Scenario) -> R`): un caso por resultado (aprueba, rechaza y
    `Unavailable`). `scenario_of` hace un `match` exhaustivo sobre
    `ModerationError`. La macro exige un campo por caso, `supported` o
    `unsupported("motivo")`, así que omitir uno no compila. Un `unsupported`
    queda como `#[ignore = "motivo"]`, visible en `cargo test`. El `NoOp`
    declara así `rejects` y `unavailable`.
  - Con esto, `hex_6_outbound_dtos_*` y la parte de
    `err_1_application_errors_*` que cubre los errores de puertos encuentran
    material. Rojo con cada inyección: `ReviewContentCommand` en `dtos`,
    `impl Error for ModerationError`, el fake devolviendo `Unavailable` ante un
    rechazo, el `NoOp` con todo `supported` y un campo omitido en la
    invocación (no compila).
- Plantilla Rust, `ARCH_REQUIRE_MATERIAL` en los tests de arquitectura. Un test
  que no encuentra nada sobre qué actuar es indistinguible de uno que verificó
  todo. `assert_no_violations` (`tests/common/mod.rs`) recibe ahora cada
  conjunto que recorrió la regla, `(qué, cuántos)`, y lo informa (visible con
  `--nocapture`). Con `ARCH_REQUIRE_MATERIAL=1`, un conjunto vacío falla con
  la regla y lo que faltó. Sin la variable pasa, porque en un proyecto nuevo
  puede ser legítimo (todavía sin `queries/`). Lo usan los 16 tests que
  recorren un conjunto. `err_1_application_errors_*` informa por separado
  hojas, contratos y errores de puertos, así la parte de puertos no se
  esconde detrás de las otras. `hex_8_kernel_depends_only_on_std` lee un solo
  manifiesto y no declara material.
  - El job `rust` del CI del harness corre `cargo test --workspace` con la
    variable activa. Con el cambio de `ModerationGateway`, ningún test queda
    sin material.
  - Rojo: con la variable, `hex_6_outbound_dtos_*` pasaba con `dtos/` borrado.
    Ahora falla con `0 tipos de ports/outbound/dtos`, y sin la variable pasa.
- Plantilla Rust, `hex_5_adapters_are_named_by_technology_and_concept` en todo
  el workspace (HEX-5, TDD-2): `src/` y `tests/` de todos los crates, incluidos
  los módulos `#[cfg(test)]`, `testing` y las funciones `#[test]`. Revisa todo
  tipo que implementa un puerto saliente o una capacidad del kernel. En código
  de test, el prefijo es `Fake`, `Fixed`, `Stub` o `Spy`. En producción, el
  prefijo no está vacío, su primera palabra no es de esa lista, y el adaptador
  vive en infraestructura. Informa por separado adaptadores de producción y
  dobles.
  - Rojo con los tres nombres que quedaban fuera: `StderrFaultReporter`
    (`apps/server`), `Recorder` (`edge/http`) y `RecordingReporter` (tests de
    `api`). Ahora se llaman `StderrFaultReporterAdapter` y
    `SpyFaultReporterAdapter`. Rojo también con cada inyección: un doble local
    `Recorder` en un test de `api`, un `FakeClockAdapter` en infraestructura y
    un `SystemClockAdapter` en `apps/server`.
- Plantilla Rust, infraestructura compartida `infrastructure/*` (HEX-1, HEX-8):
  el anillo driven fuera de los contextos, para los adaptadores de las
  capacidades del kernel. `infrastructure/stderr` (`infrastructure-stderr`)
  tiene `StderrFaultReporterAdapter`, con un test de su línea de registro, y lo
  cablea `apps/server`. Los tests de arquitectura lo clasifican como
  `Infrastructure` sin contexto, así que HEX-1 solo le deja ver el kernel. El
  gate de clippy del hook `Stop` lo incluye (`architected_packages`).

### Cambiado
- TDD-2: la lista **cerrada** de prefijos de dobles (`Fake`, `Fixed`, `Stub`,
  `Spy`), que aplica a todos los dobles, también a los locales a un solo
  archivo de test. HEX-5: esos prefijos están prohibidos en producción, y los
  adaptadores de producción viven en infraestructura, también los de las
  capacidades. El ejemplo de `ModerationGateway` pasa de
  `StubModerationAdapter` a `NoOpModerationAdapter`, porque `Stub` es de
  dobles. Lo mismo en la skill `tdd` y en `stacks/rust/README.md`.
- Ejemplos de HEX-6 y ERR-3, en core y en las skills `hexagonal-architecture`
  y `error-handling`: los nombres coinciden con el código
  (`ReviewContentRequest`, `ModerationVerdict` con `Rejected`,
  `ModerationError.Unavailable`, y las hojas `ContentRejected` y
  `DependencyUnavailable`). La verificación de ERR-3 pide un caso por
  resultado y que un escenario no soportado se declare.

## 0.9.0 — 2026-11-12

Plugins: `craft-backend` 0.7.0 y `craft-web` 0.3.0. Cierra el inventario de
promesas automatizables sin test y verifica la plantilla Astro de punta a
punta en el CI del harness.

### Agregado
- CI del harness, job `astro-e2e` para `stacks/astro/template`: `npm run build`,
  e2e con Playwright contra `wrangler dev` (WEB-4, WEB-6, WEB-7 y WEB-9) y
  Lighthouse CI con los presupuestos de WEB-5, con el Google Chrome del runner:
  el Chromium de Playwright aborta en Ubuntu 24.04 por el sandbox.
  Corre cuando un pull request o un push cambia `stacks/astro/` (job
  `astro-changes`, con `git diff` contra el merge-base y sin acciones de
  terceros), cada lunes y con `workflow_dispatch`. La ejecución semanal solo
  corre este job. Sube los reportes como artefacto.
  - Corrido localmente por primera vez (Node 24.19, Chromium 1254): los 16 e2e
    en verde, y Lighthouse en 1.0 en performance, accesibilidad,
    best-practices y SEO en las cinco páginas, con LCP de unos 760 ms, CLS
    menor que 0.001 y TBT 0. No se tocó ningún umbral. Rojo: un `<p>` con
    `style` inline en `/` deja best-practices en 0.92 (la CSP lo bloquea y
    queda un error de consola), y Lighthouse sale con 1.
- Plantilla Rust, `tests/ports.rs::hex_3_domain_does_not_use_kernel_io_primitives`
  (HEX-3). El nombre no distingue un puerto de una abstracción de dominio
  legítima, así que el test usa la semántica: un puerto implica E/S. Falla si
  un crate de `domain` nombra `BoxFuture`, `Fault` o `Failure` del kernel por
  ruta (`kernel::Fault`, `kernel::fault::Fault`), por nombre importado o con
  alias (`use kernel as k`, `use kernel::{Failure as F}`), también dentro de un
  `macro_rules!`: recorre los tokens, no solo los ítems. `use kernel::*` falla
  porque no se puede verificar. Rojo con cada inyección: un trait de dominio
  que devuelve `BoxFuture` (la del encargo), la ruta completa, los dos alias,
  la macro y el glob. Un `enum Failure` o un `struct Fault` propios del
  dominio, y un `BoxFuture` en un comentario, no son violación.
- Plantilla Rust, `tests/errors.rs::err_1_application_errors_do_not_implement_std_error`
  (ERR-1 en `application`). Mismo motivo que en el dominio: el
  `impl From<E: Error> for Fault` los absorbería en el árbol B. Protege las
  hojas de `errors.rs`, los `*Error` de `commands/` y `queries/`, y los errores
  declarados de los puertos: los `*Error` de `ports/` y todo `E` de un
  `Failure<E>` en `ports/`. Busca el `impl` en cualquier archivo del crate,
  con ruta completa o con alias de `Error`. Un `impl` generado por macro sobre
  `$tipo` cuenta, porque no se puede resolver. Rojo con cada inyección: una
  hoja de `errors.rs`, `CreateCommunityError` implementado desde `lib.rs`, un
  error de puerto vía `Failure<E>` con alias, un `*Error` de `ports/` y una
  macro. Un tipo privado del handler fuera de esas categorías no es violación.
  El detector de `impl Error` del test del dominio pasa a una función común.
- Plantilla Rust, `tests/output.rs::err_4_core_does_not_write_to_output` (ERR-4).
  HEX-2 ya impedía los crates de logging en el núcleo; faltaban las macros del
  lenguaje. Falla si un crate de `domain` o `application` invoca `println!`,
  `eprintln!`, `print!`, `eprint!` o `dbg!` fuera de `#[cfg(test)]`. Recorre los
  tokens, así que también las encuentra con ruta (`std::dbg!`), dentro de otra
  macro (`vec![println!(…)]`) y en un `macro_rules!`. Exento lo que exige
  `test`: `#[cfg(test)]`, `#[cfg(all(test, …))]`, `#![cfg(test)]` y los
  archivos de un `#[cfg(test)] mod x;`. El módulo `testing`
  (`cfg(any(test, feature = "testing"))`) no está exento, porque compila sin
  `test`. Rojo con cada macro en `domain` y en `application`, con `std::dbg!`,
  dentro de `vec!`, en un `macro_rules!`, en `testing` y en un `mod x;` externo
  sin `cfg(test)`. Un módulo `#[cfg(test)]` en línea o externo, un
  `cfg(all(test, unix))`, un comentario y un string no son violación.
- Plantilla Astro, `tests/unit/env.test.ts` (WEB-10). El `.gitignore` se evalúa
  con `git check-ignore`, no con una imitación de sus reglas, en un repo
  temporal que solo tiene el `.gitignore` de la plantilla y sin configuración
  global. Dentro del harness, el `.gitignore` de la raíz también ignora `.env`
  y daría un falso verde. Comprueba que ignora `.env`, `.env.local`,
  `.env.production`, `.dev.vars` y `src/.env`, que no ignora `.env.example`, y
  que cada línea de `.env.example` que no es comentario es `CLAVE=` sin valor.
  Rojo al quitar cada una de las cuatro reglas del `.gitignore` y al poner un
  valor en `.env.example`.
- `scripts/check_harness.py`, código `MISSING-TEST` (VER-1). Todo test citado
  entre comillas invertidas en una sección "Verificación" o en una tabla de
  Enforcement tiene que existir. Revisa los párrafos `**Verificación…**`, las
  secciones con encabezado "Verificación" o "Enforcement" y las tablas con una
  columna así. Quedan fuera los bloques de código y el CHANGELOG. Hay dos
  clases de identificador:
  - Una función con prefijo de principio (`hex_4_…`, `err_1_…`, con
    comodines como `hex_2_core_*`) tiene que coincidir con al menos una
    función de test de la plantilla. Si la cita trae archivo
    (`tests/naming.rs::hex_4_*`), la función tiene que estar en ese archivo.
  - Un archivo de test (`routes.test.ts`, `tests/naming.rs`) tiene que existir.

  Un documento de `stacks/<x>/` se compara con `stacks/<x>/template`, y los
  demás (`core/`, el README) con todas las plantillas. Solo cuentan como test
  las funciones de un directorio `tests/` y las que llevan `#[test]`.
  - Tests con el fixture `missing_test/`: Enforcement de Rust, tabla de
    Verificación de Astro y párrafos de `core/`. Rojo primero: 3 de 4
    fallaban antes de implementar. El cuarto, nada se comprueba fuera de las
    secciones, pasaba vacío. Se verificó que anular cada regla hace fallar al
    menos un test (8 mutaciones): solo funciones de test, el archivo citado,
    los bloques de código, el fin de sección, el fin de párrafo, la plantilla
    del stack, las tablas sin columna de verificación y la búsqueda misma.
  - Sobre el repo real encontró `hex_1` a secas en la fila HEX-3 del
    Enforcement de Rust: ninguna función se llama así. Ahora es `hex_1_*`.
    Inyección: renombrar `hex_3_…` en `tests/ports.rs` y quitar `env.test.ts`
    dan un `MISSING-TEST` cada uno.

### Decisiones
- El job `astro-e2e` vive en el workflow del harness, y no se cambió el CI
  propio de la plantilla: ese es el que hereda un sitio nuevo. `schedule` y
  `workflow_dispatch` son del workflow entero, así que los otros jobs se
  saltan la ejecución semanal.
- HEX-3 se verifica por las primitivas de E/S del kernel, como pide el
  encargo. Un trait de dominio con asincronía propia (`async fn`,
  `impl Future`, `Pin<Box<dyn Future>>` escrito a mano) no lo detecta: queda
  en el inventario.
- ERR-1 en `application` protege tres categorías (hojas, contratos y errores
  de puertos). Un tipo privado de un handler que implementa `Error` no es
  violación, porque no cruza ninguna frontera.
- ERR-4: el módulo `testing` (`cfg(any(test, feature = "testing"))`) no está
  exento, porque compila sin `test`.
- WEB-10 usa `git check-ignore` en un repo temporal en vez de reimplementar
  la semántica de `.gitignore`. Necesita `git` en el `PATH`, que ya está en el
  CI y donde se desarrolla.
- `MISSING-TEST` deja fuera el CHANGELOG, porque registra un momento: un test
  renombrado después no lo invalida.

### Inventario de las secciones "Verificación"

> **Errata.** Esta sección se escribió antes de publicar 0.9.0. "Los cambios
> sin publicar" son los de esta versión, y "la rama no está publicada"
> describe ese momento. El job `astro-e2e` corrió y pasó en GitHub, también
> Lighthouse, en el pull request #3 y en el push a `main` de `5b4879e`. Desde
> la siguiente versión, el inventario vive en `core/verification.md`.

Lo que dejan resuelto los cambios sin publicar: HEX-3, ERR-1 en `application`,
ERR-4, WEB-10, VER-1 (tests citados), y WEB-4, WEB-5, WEB-6, WEB-7 y WEB-9 en el
CI del harness.

| Estado | Promesas |
|--------|----------|
| Cubiertas | HEX-1, HEX-2, HEX-3 (primitivas de E/S del kernel en `domain`), HEX-4, HEX-5 (puertos y adaptadores), HEX-6, HEX-8, TDD-2 (dependencias), ERR-1 (`domain` y `application`), ERR-2 (exhaustividad del compilador), ERR-4 (transporte y logging por HEX-2, macros de salida por `err_4_*`), WEB-1, WEB-2, WEB-3, WEB-4 (axe), WEB-5 (Lighthouse), WEB-6, WEB-7 (terceros), WEB-8, WEB-9 (metadatos), WEB-10 (schema y `.gitignore`), VER-1 (tests de arquitectura en CI y tests citados que existen), RS-1, RS-3, RS-4, AS-4, AS-5, AS-6 |
| Asignadas al revisor | HEX-7, TDD-1, TDD-2 (forma), RS-2 (`panic!` solo para invariantes), ERR-3 (semántica), WEB-4 (`alt`), WEB-7 (aviso), WEB-9 (JSON-LD) |
| Automatizables sin test | ERR-3 (un caso por variante): la batería de contrato es el lugar, pero la plantilla no tiene puertos con errores declarados contra los que probar el test. HEX-3 con asincronía propia del dominio (`async fn`, `impl Future`): el encargo acotó el test a las primitivas del kernel |
| Configuradas sin verificar | Ninguna. WEB-5 corrió localmente con los umbrales intactos. El job `astro-e2e` todavía no corrió en GitHub, porque la rama no está publicada |
| No automatizables y sin revisor | ERR-2 (un test por variante), AS-3 (código en inglés) |

## 0.8.0 — 2026-11-12

Plugins: `craft-backend` 0.6.0 y `craft-web` 0.2.0. Publica lo que estaba en
`main` bajo "Sin publicar": hasta ahora lo recibía bajo 0.5.2 y 0.1.2 quien
instalaba desde GitHub.

### Agregado
- `scripts/check_harness.py --base REF`: compara con el merge-base de `REF` y
  `HEAD` lo que entra a `main`. `VERSION-NOT-BUMPED` falla si cambió un
  archivo que llega a un plugin y su `version` no es mayor. Llega a un plugin
  lo que está en su directorio o lo que alcanza por symlinks, también los
  anidados en directorios enlazados, sin bajar a `target/` ni a
  `node_modules/`. `CHANGELOG-UNRELEASED` falla si queda una sección "Sin
  publicar". Sin `--base`, el verificador hace lo de siempre: en las ramas
  "Sin publicar" es válido.
  - Tests con el fixture `version_bump/`: dos plugins y symlinks a `core/` y
    a una plantilla. Cada test lo copia a un repo git temporal, con un commit
    base y otro con el cambio. Cubren un archivo alcanzado por symlink, uno
    dentro de un directorio enlazado, uno dentro del plugin, archivos nuevos y
    borrados, un archivo que no llega a ningún plugin, una versión que baja, un
    plugin nuevo, "Sin publicar" con y sin `--base`, y la CLI. Rojo primero: 10
    fallaban antes de implementar. Se verificó que anular cada regla hace
    fallar al menos un test: los symlinks a archivos, los directorios
    enlazados, la versión mayor, "Sin publicar", los borrados y el plugin
    nuevo.
- CI: el job del verificador hace checkout con `fetch-depth: 0` y corre
  `--base`. En un pull request hacia `main` usa su base, y en un push a `main`
  el commit anterior.
- README: secciones "Publicar una versión" y "Desarrollar el harness".
- Plantilla Rust, batería de contrato de `CommunityRepository` en
  `application/src/testing/contracts/community_repository.rs` (TDD-2). Tiene
  cinco casos `async`, cada uno con la fábrica del adaptador:
  - encuentra lo guardado por su slug;
  - un slug desconocido es `None` y no un error;
  - el slug se compara entero;
  - con varias comunidades, cada slug encuentra la suya;
  - guardar con un id existente reemplaza la comunidad.

  La macro `community_repository_contract!` genera un `#[test]` por caso y
  recibe el `run` de quien la invoca. Corre contra `FakeCommunityAdapter` (en
  `application`) y contra `InMemoryCommunityAdapter`. Reemplaza los tres tests
  propios del adaptador en memoria, que ahora son casos de la batería.
- Plantilla Rust, `tests/kernel.rs::hex_8_*` (HEX-8). Uno falla si el kernel
  declara cualquier dependencia: `[dependencies]`, `[dev-dependencies]`,
  `[build-dependencies]` o las de `[target.…]`. Así las firmas de sus capacidades
  solo pueden usar `std` y kernel. El otro falla si un trait público del kernel
  no es un marcador de modelo (`ValueObject`, `Entity`, `AggregateRoot`,
  `Identifier`) ni una capacidad de la lista cerrada (`Clock`, `IdGenerator`,
  `FaultReporter`). Las dos listas viven en `tests/common/mod.rs`.
- Plantilla Rust, `tests/naming.rs::hex_5_adapters_are_named_by_technology_and_concept`
  (HEX-5, segunda mitad). En `infrastructure`, todo tipo que implementa un
  puerto de `ports/outbound` de su contexto o una capacidad del kernel se llama
  `{Prefijo}{Concepto}Adapter`, con prefijo no vacío. Concepto es el puerto sin
  su sufijo de rol, o el nombre completo si es una capacidad.
- Plantilla Rust, `tests/naming.rs::hex_4_use_case_contracts_do_not_expose_domain_types`
  (HEX-4). Recorre los crates de `application`. Falla si un campo público o una
  variante de `*Command`, `*Query`, `*Response` o `*Error` (en `commands/` y
  `queries/`) nombra un tipo del dominio, o si lo nombra una firma de
  `ports/inbound` o un `pub use {ctx}_domain::…`. Detecta la ruta completa, el
  nombre importado (también con alias o desde un módulo importado) y el tipo
  anidado en genéricos. También falla con un glob del dominio junto a un
  contrato, porque no se puede verificar. No son violación
  `impl From<&Community> for …Response` ni los `use` de `handler.rs`. Cubre lo
  que Cargo no ve: `api` puede usar un valor de dominio que le llega por un
  campo público sin declarar el crate. Verificado inyectando cada caso: campo
  de `Response` (el del encargo), campo de `Command` con ruta completa,
  variante de `Error` con alias de módulo, parámetro del `UseCase`, `pub use`
  en `lib.rs` y glob.
- `LICENSE` MIT en la raíz (2026, Kumelemuel). Los `plugin.json` ya declaraban MIT.
- `.gitignore` de la raíz: además del bytecode, ignora `target/`,
  `node_modules/`, `.env` y `.env.*` (salvo `.env.example`), `.dev.vars` y
  `.DS_Store`. No había archivos generados en el índice: `6587a49` ya había
  sacado `__pycache__/`.
- Los hooks de ambos plugins comprueban la versión de Python al arrancar. Con
  una versión menor que 3.11 (`tomllib`), lo avisan por stderr y salen con 0,
  igual que con `FileNotFoundError`. El README lo documenta en **Hooks**.
  Verificado simulando Python 3.10 en los dos scripts (aviso y salida 0), y con
  3.11 y 3.14 reales.

### Cambiado
- README, **Instalación**: para desarrollar el harness ya no se recomienda
  `claude plugin install` desde el clon local. Basta con agregar el marketplace
  local y habilitar los plugins en `enabledPlugins` (ver **Verificado**).
- TDD-2: los dobles de los puertos viven donde los tests del núcleo pueden
  verlos. Se nombran como adaptadores, con prefijo `Fake`, `Fixed` o `Stub`, y
  pasan la misma batería de contrato que los adaptadores reales. El adaptador en
  memoria de infraestructura es de producción, no un doble. Nuevo antipatrón:
  "Fake sin test de contrato" → "Batería de contrato compartida".
- ERR-3, **Verificación**: un caso por variante declarada en la batería de
  contrato del puerto, provocada con un parámetro de la fábrica.
- Skill `tdd`: los dobles siguen la regla nueva en vez de "`InMemory…Adapter`".
- Plantilla Rust: `FakeCommunityRepository` → `FakeCommunityAdapter` y
  `FixedIdGenerator` → `FixedIdGeneratorAdapter`. `hex_5_adapters_*` también
  recorre `application/src/testing.rs` y `src/testing/`.
- Plantilla Rust: `FakeCommunityAdapter::save` reemplaza por id. Antes
  agregaba al final, como un registro de eventos (ver **Verificado**).
- `stacks/rust/README.md`: la sección de tests explica dónde vive cada batería,
  cómo se ejecuta en cada capa (también con `tokio` para Postgres) y cómo se
  agrega un puerto nuevo. La disposición y Enforcement la incluyen.
- HEX-8 reconoce las **capacidades técnicas transversales**, con criterio y
  lista cerrada: `Clock`, `IdGenerator` y `FaultReporter`. El criterio exige que
  sea técnica, sin vocabulario de negocio, usada por más de un contexto y con
  firma solo de tipos estándar y del kernel. Su nombre no lleva sufijo de rol;
  es la única excepción a HEX-5 para puertos y a HEX-3 para su ubicación. Sus
  adaptadores sí siguen HEX-5. Sale "dentro del kernel, `domain` no depende de
  `application`", que describía el kernel de Java. La reemplaza "si el kernel se
  divide en capas, HEX-1 rige dentro de él". HEX-3 y HEX-5 remiten a la
  excepción. Nuevo antipatrón: "Agregar un trait al kernel porque varios
  contextos lo usan" → "Solo capacidades de la lista de HEX-8".
- HEX-5, **Verificación**: un test por mitad (puertos y adaptadores).
- ERR-4 cita `FaultReporter` como capacidad del kernel, también en su antipatrón.
- Plantilla Rust: `UuidIdGenerator` pasa a `UuidIdGeneratorAdapter`, en
  `uuid_id_generator.rs` (antes `uuid_id.rs`), también en el composition root.
  Los comentarios del kernel llaman "capacidad" a `IdGenerator` y `FaultReporter`.
- `hexagonal-architecture`: el bloque del kernel describe las capacidades.
  `stacks/rust/README.md`: fila "Capacidades del kernel" (antes "Generación de
  IDs"), Enforcement con los dos tests y violaciones típicas nuevas.
- TDD-1, **Verificación**: deja de prometer un hook. No es automatizable de
  forma fiable, porque los hooks garantizan verde y no rojo primero. Queda
  asignado al revisor: todo cambio de producción del diff trae el test que lo
  exige y, con varios commits, el test aparece antes o junto a la producción.
  `architecture-reviewer` (punto 5) explica cómo revisarlo: archivos del diff,
  hunks dentro de `#[cfg(test)]` en Rust y `git log --reverse --name-only`.
  `site-auditor` suma el punto 8 con la misma regla para los sitios. Ahí la
  producción es la lógica (`src/lib/`, `src/actions/`, rutas, seguridad,
  middleware y config), no el contenido ni los estilos.
- TDD-2, **Verificación**: apunta a `hex_2_core_*`, que ya leía las
  `[dev-dependencies]`. Por eso no se agregó un test nuevo: con `tokio` como
  dev-dependency de `communities-application`, ese test ya falla. El test y su
  mensaje lo dicen ahora de forma explícita. La forma de los tests (contenedor,
  mocks de librería) queda asignada al revisor.
- HEX-4, **Verificación**: describe el test nuevo y por qué Cargo no basta.
- `stacks/rust/README.md`: la tabla de Enforcement suma el contrato de HEX-4,
  TDD-2 en `hex_2_core_*` y TDD-1 en el revisor.
- Las siete skills nombran en su descripción el tipo de proyecto donde aplican.
  `tdd` y `error-handling` quedan acotadas a backends con capas
  domain/application/api/infrastructure, como `hexagonal-architecture`. `tdd`
  conserva sus disparadores, incluido "un test falla y hay tentación de cambiar
  el test". `tdd`, `hexagonal-architecture` y `web-principles` dicen a qué
  proyectos no aplican. `client-delivery` se acota a sitios informativos.
- `astro-stack` y `rust-stack` piden cargar sus skills de principios antes de
  crear o modificar algo. Antes solo decían que las complementaban, y en el
  sitio Astro el agente cargaba `astro-stack` sin `web-principles`.
- README, **Instalación**: recomienda instalar cada plugin con
  `--scope project` y explica por qué. Las skills se cargan por su
  descripción, no por detección del proyecto como los hooks.
- `craft_hooks.py`: `rustfmt` usa la edición del workspace
  (`[workspace.package].edition`, o `[package].edition` del manifiesto raíz) en
  vez de 2024 fija. 2024 queda como valor por defecto. Verificado con un
  workspace de edición 2021 y un `let gen=1;` sin formatear: con la edición
  fija, `rustfmt` no lo parsea (`gen` está reservada en 2024) y el archivo queda
  igual. Con la del workspace, lo formatea.
- Ejemplos de HEX-4, HEX-5 y HEX-6 (en `core/principles/hexagonal.md` y en
  `hexagonal-architecture`): pasan al dominio de la plantilla (comunidades).
  Usan `CommunityRepository`, `ModerationGateway`, `ModerationVerdict`,
  `UserProfile` y `ReviewContentCommand`. Cada ejemplo sigue ilustrando la
  misma regla. Las entradas anteriores del CHANGELOG usan ya los nombres
  nuevos.
- ERR-3 (core y `error-handling`) gana un ejemplo: si el servicio de moderación
  rechaza el nombre de una comunidad, el puerto devuelve éxito con un
  `ModerationVerdict` de rechazo. Si no responde a tiempo, devuelve
  `ModerationError.Unavailable`.

### Verificado
- Documentación de Claude Code consultada con 2.1.316 ("Plugin loading
  reference" y "Host and maintain a marketplace"). La versión manda: "Users get
  a new copy only when the plugin's computed version differs from the one they
  have". Un plugin con ruta relativa en un marketplace agregado desde una ruta
  local "loads in place" y no lo controla `version`. El modo *link* es de las
  fuentes `command` y no aplica a este marketplace.
- Marketplace local con `CLAUDE_CONFIG_DIR` aislado, en Claude Code 2.1.316:
  - Con `claude plugin install`, la caché copia igual los dos plugins
    (1,3 GB, `target/` incluido), aunque la sesión no la usa. El `init` de
    `claude -p` muestra `path` en `plugins/craft-backend` del repo, no en la
    caché.
  - Sin `install`, solo con `enabledPlugins` en `.claude/settings.json` del
    proyecto: la sesión carga las siete skills desde el repo. La caché queda en
    12 KB, sin `target/` ni `node_modules/`. Una skill de prueba creada en
    `plugins/craft-web/skills/` aparece en la sesión siguiente sin reinstalar,
    y después se borró.
  - Se borraron los directorios aislados. `known_marketplaces.json` del usuario
    no cambió.
- La batería de `CommunityRepository` encontró una divergencia que ya existía.
  El fake hacía `push` en `save`: tras guardar el id `c-1` dos veces,
  `find_by_slug` seguía encontrando el slug anterior. El adaptador en memoria
  reemplaza por id. Ningún handler guarda dos veces el mismo id, así que no
  rompía nada todavía. Falló solo con el fake; se corrigió el fake.
- Divergencia inyectada en el fake y revertida: con `find_by_slug` por prefijo
  (`starts_with`), falla `find_by_slug_matches_the_whole_slug` para el fake y
  pasa todo para el adaptador en memoria. La del encargo (ignorar mayúsculas)
  también se inyectó y no falla nada. `CommunitySlug::new` normaliza a
  minúsculas, así que el puerto nunca recibe dos slugs que difieran solo en eso.
- Con el fake renombrado temporalmente a `FakeCommunityRepository`, falla
  `hex_5_adapters_*` con `testing.rs:68`. Revertido.
- `run` como closure (la forma del ejemplo con `tokio`) compila y pasa la
  batería con el adaptador en memoria.
- HEX-8, inyectado y revertido: un `pub trait CommunityLookup` en
  `kernel/src/lib.rs` (falla el test de traits, con archivo y línea) y
  `uuid` en `[dependencies]` del kernel (falla el de dependencias).
- HEX-5 adaptadores: en rojo con `UuidIdGenerator` antes del renombre, y en
  verde después. Inyectado y revertido en infraestructura:
  `PostgresCommunityRepositoryAdapter` (repite el rol) y `CommunityAdapter`
  (sin prefijo). Fallan los dos, también con la ruta completa del trait.
- Alcance de las skills, con sesiones headless reales sobre copias de las
  plantillas y ambos plugins instalados a nivel de usuario (el peor caso).
  - Astro, "agrega una página de servicios": antes del cambio en `astro-stack`
    solo se cargaba `astro-stack`. Después se cargan `astro-stack` y
    `web-principles`. `tdd` y `hexagonal-architecture` no se cargaron en
    ninguna de las dos sesiones.
  - Rust, "agrega el caso de uso para renombrar una comunidad": se cargan
    `rust-stack`, `hexagonal-architecture`, `error-handling` y `tdd`, antes y
    después del cambio.

### Decisiones
- Cada merge a `main` que cambie el contenido de un plugin sube su versión
  (semver: corrección → patch; regla o skill nueva → minor). "Sin publicar"
  solo vive en ramas. Claude Code detecta las actualizaciones por la versión
  calculada: primero `version` del `plugin.json`, luego la de la entrada del
  marketplace y, sin ninguna de las dos, el commit. Con `version` fijada, quien
  ya tiene esa versión no recibe commits nuevos.
- Esta release es minor en los dos plugins: trae reglas nuevas (HEX-8 con
  capacidades, la batería de contrato de TDD-2, el punto TDD-1 de los
  revisores) y skills con alcance nuevo.
- La lista cerrada de capacidades vive en el código en `tests/common/mod.rs`
  (`CAPABILITIES`), junto a los marcadores (`MODEL_MARKERS`). La usan el test
  del kernel y el de nombres de adaptadores. Los marcadores son los que HEX-8
  nombra. Los "marcadores de error y de evento" que menciona sin nombrar
  tendrán que nombrarse en HEX-8 antes de entrar al kernel.
- `Clock` está en la lista aunque la plantilla aún no lo use.
- El test de dependencias del kernel lee también `[dev-dependencies]`,
  `[build-dependencies]` y `[target.…]`. El encargo pedía `[dependencies]`; una
  dependencia de test o de plataforma también rompe "solo `std`".
- La batería es `async` y no elige ejecutor: cada caso es una `async fn`, y la
  macro recibe el `run`. Una sola `async fn` con todos los casos habría sido
  más simple, pero cortaría en el primer fallo y mostraría un solo test. La
  lista de casos se repite entre las `async fn` y la macro, en el mismo archivo.
- `CommunityRepository` no declara errores, así que su fábrica no tiene
  parámetros. La forma con escenario (`impl Fn(Scenario) -> R`) queda
  documentada en la guía de Rust, sin un puerto de la plantilla que la use.
- Los dobles quedan en `testing.rs`, y las baterías en `testing/contracts/`.
- El test de nombres solo recorre `infrastructure` y el `testing` de
  `application`. Quedan fuera de su alcance, y no se renombraron, los tipos que
  implementan `FaultReporter` en el composition root (`StderrFaultReporter`),
  en `edge/http` y en los tests de `api`.

### Inventario de las secciones "Verificación"

Lo que dejan resuelto los cambios de esta versión: HEX-4 (contrato), TDD-1
(revisor), TDD-2 (incluidos los dobles con batería de contrato), HEX-5
(adaptadores) y HEX-8. El resto queda para otro encargo:

| Estado | Promesas |
|--------|----------|
| Cubiertas | HEX-1, HEX-2, HEX-4, HEX-5 (puertos y adaptadores), HEX-6, HEX-8, TDD-2 (dependencias), ERR-1 en `domain`, ERR-2 (exhaustividad del compilador), WEB-1, WEB-2, WEB-3, WEB-6, WEB-7 (terceros), WEB-8, WEB-9 (metadatos), RS-1, RS-3, RS-4, AS-4, AS-5, AS-6 |
| Asignadas al revisor | HEX-7, TDD-1, TDD-2 (forma), RS-2 (`panic!` solo para invariantes), ERR-3 (semántica), WEB-4 (`alt`), WEB-7 (aviso), WEB-9 (JSON-LD) |
| Automatizables sin test | HEX-3 (puertos en `domain`), ERR-3 (un caso por variante: la batería de contrato es el lugar, pero nada comprueba que cada variante tenga su caso, y la plantilla no tiene puertos con errores declarados), ERR-1 (errores de `application`), ERR-4 (`println!` y `eprintln!` en el núcleo), WEB-10 (`.gitignore`), VER-1 (el verificador no comprueba que el test citado exista) |
| Configuradas sin verificar | WEB-4, WEB-5 y WEB-9 con Lighthouse: nunca corrió localmente |
| No automatizables y sin revisor | ERR-2 (un test por variante), AS-3 (código en inglés) |

## 0.7.0 — 2026-11-12

Plugins: `craft-backend` 0.5.2 y `craft-web` 0.1.2.

### Agregado
- `scripts/check_harness.py`: verificador de consistencia del harness (VER-1
  aplicado al propio repo). Usa Python 3.11+ y solo la biblioteca estándar.
  Sale con un código distinto de 0 e imprime una línea `ruta:línea: CÓDIGO:
  mensaje` por problema. Detecta IDs citados sin definir o definidos dos veces,
  symlinks y enlaces relativos de Markdown rotos, frontmatter de skills y
  subagentes (`name`, `description`, `name` igual a su carpeta o archivo),
  rutas de la descripción de una skill de stack que no existen en la plantilla,
  y versiones de stack distintas entre `stacks/README.md` y la guía. Además,
  conteos de tests en la documentación fuera del CHANGELOG (`VOLATILE-COUNT`).
  - Tests con `unittest` y fixtures en `scripts/tests/fixtures/`: un mini-repo
    válido y uno por cada tipo de problema (12 tests). Se verificó que anular
    cada comprobación hace fallar al menos un test.
- `.github/workflows/harness.yml`: el verificador y sus tests; en la plantilla
  Rust, `cargo fmt --check`, `clippy -D warnings` y `cargo test --workspace`; en
  la plantilla Astro, lint, `astro check` y los tests unitarios. Los e2e y
  Lighthouse siguen en el CI propio de la plantilla.
- README: sección "Verificación del harness". La estructura ahora incluye
  `craft-web` y `scripts/`.

### Cambiado
- `plugins/craft-backend/hooks/__pycache__/*.pyc` deja de estar versionado (viajaba
  a la caché de los plugins). `.gitignore` en la raíz con `__pycache__/` y `*.pyc`.
- Skill `rust-stack`: la descripción ya no menciona `apps/api` (desapareció en
  0.5.0). Ahora lista `contexts/*/api` y `edge/http`. Las rutas de las
  descripciones de `rust-stack` y `astro-stack` van entre comillas invertidas
  para que el verificador las compruebe. En `astro-stack`, "wrangler" pasa a
  `wrangler.jsonc`.
- `stacks/README.md`: Rust v0.1 → v0.2, igual que su guía.
- `hexagonal.md`, `errors.md` y `tdd.md`: "pendiente de validar en Rust" pasa a
  "validado en Rust" (plantilla y migración de `communities`, 0.3.0–0.5.0).
- Sin conteos de tests en `stacks/rust/README.md`, `stacks/astro/README.md` ni
  `stacks/rust/template/README.md`. Dicen "todos en verde" y enlazan al CI. El
  encabezado de Astro decía 22 unitarios y el CHANGELOG, 21.

### Verificado
- Verificador sobre el repo real, antes de corregir: `stacks/README.md` (Rust
  v0.1 frente a v0.2) y, una vez puestas las rutas entre comillas invertidas,
  `apps/api` en `rust-stack`. Después de corregir: exit 0.
- Inyectado en el repo real y revertido (comparado byte a byte con una copia):
  un ID `HEX-n` inexistente en una skill, un symlink roto en `references/`,
  `edge/grpc` en la descripción de `rust-stack`, `ERR-2` duplicado, un enlace a `LEEME.md`, un
  `name` distinto de su carpeta, un subagente sin `description` y Astro v0.3 en
  el índice. Se detectaron los 8, uno por línea, con exit 1.
  `36 tests` en `stacks/rust/README.md`: `VOLATILE-COUNT`, exit 1.
- Los comandos del CI, en local: fmt, clippy y 36 tests de Rust en verde; lint,
  `astro check` (0 errores) y 22 tests unitarios de Astro en verde.
- Instalación desde GitHub (no desde el clon local), con Claude Code 2.1.316,
  sobre `main` en `734c5cf` (0.6.0). Se usó un `CLAUDE_CONFIG_DIR` aislado para
  no chocar con el marketplace local del mismo nombre:
  `claude plugin marketplace add kumelemuel/ai-harness` e
  `install craft-backend@ai-harness` / `craft-web@ai-harness`.
  - La caché no tiene symlinks (`find … -type l` vacío): cada `references/` se
    materializó como archivos reales, incluidos los directorios `template/`.
  - `diff -r` entre la caché y una copia con `cp -L` de cada plugin, desde
    `git archive 734c5cf`: idéntico, salvo el marcador `.in_use`. No hay archivos
    vacíos.
  - Los cuatro hooks se ejecutaron con el comando de su `hooks.json`, con
    `${CLAUDE_PLUGIN_ROOT}` apuntando a la caché, sobre una copia de la
    plantilla Rust: pasan con un cambio limpio, y `post-edit` bloquea (exit 2,
    HEX-5) al inyectar `CommunityCachePort`.
  - Sesión real de Claude (`claude -p`) contra la instalación desde GitHub, con
    la configuración del usuario: se cambió el marketplace a
    `kumelemuel/ai-harness` de forma temporal, sin la caché previa. Un shim de
    `python3` registró que los cuatro hooks corrieron desde
    `~/.claude/plugins/cache/ai-harness/…`, con `CLAUDE_PLUGIN_ROOT` resuelto a
    esa ruta. Al pedir `CommunityCachePort`, `post-edit` bloqueó por HEX-5; el
    gate de Stop bloqueó una vez y luego dejó terminar (`stop_hook_active`).
  - Hallazgo: la instalación desde ruta local copia a la caché los artefactos
    sin versionar. `craft-backend` arrastra el `target/` de la plantilla Rust
    (927 MB). La instalación desde GitHub solo copia lo versionado.
  - Se desinstaló todo y se borró el directorio aislado. Se restauró el
    marketplace local desde `main`; `settings.json` quedó idéntico y la caché
    tiene las mismas fuentes.

## 0.6.0 — 2026-11-12

Plugins: `craft-backend` 0.5.1 y `craft-web` 0.1.1.

### Cambiado
- Gate de Stop de `craft-backend` y `craft-web`: el mensaje ya no empuja a
  "corregir" cualquier rojo. Distingue dos casos: si el fallo lo causó el cambio
  del agente, lo corrige (VER-1); si el rojo es intencional (fase roja de TDD) o
  el agente cree que el test está mal, no lo modifica, explica el estado y
  termina (TDD-1). La skill `tdd` y los README de `stacks/rust` y `stacks/astro`
  dicen lo mismo con las mismas palabras.
- Plantilla Rust: los errores de dominio (`domain_error!`) ya no implementan
  `std::error::Error`, solo `Debug` y `Display` (ERR-1, RS-2). Antes, en una
  función que devuelve `Result<_, Fault>`, un `?` sobre un error de dominio lo
  convertía en `Fault` por el `impl From<E: Error> for Fault`, y el fallo de
  negocio terminaba como un 500 genérico. Ningún código dependía de esa
  conversión: el workspace compiló sin cambios.
- `core/principles/errors.md`, ERR-1: ningún error del árbol A pasa al árbol B
  de forma implícita, y se agrega la violación típica correspondiente.
- `stacks/rust/README.md`: fila "Error de dominio" en la tabla de RS-2, el
  párrafo sobre `Fault` corregido (el compilador obliga a traducir tanto hacia
  `Failure<E>` como hacia `Fault`), la regla en Enforcement y la fila en
  "Violaciones típicas". Skill `rust-stack`: la regla en el bullet de RS-2.

### Agregado
- Plantilla Rust: test de arquitectura
  `tests/errors.rs::err_1_domain_errors_do_not_implement_std_error` (`syn`).
  Detecta `impl Error for …` en los crates `domain` con cualquier ruta
  (`Error`, `std::error::Error`, `::core::error::Error`, un alias `use … as`),
  incluido el cuerpo de un `macro_rules!`. Informa la línea, para lo que se
  activa `span-locations` de `proc-macro2`. La plantilla pasa a 36 tests.
- `core/principles/web.md`: principios WEB-1 a WEB-10 para sitios informativos
  (estático, rutas, contenido tipado, a11y, rendimiento, CSP, privacidad,
  formularios, SEO, secretos). Destilados de kumelemuel.dev y kidus-akaal.com.
- `stacks/astro/`: guía con las decisiones AS-1 a AS-6 y plantilla ejecutable
  (Astro 7 + Cloudflare Workers + Tailwind 4). Build y `astro check` limpios,
  21 tests unitarios y 16 e2e. Los e2e corren contra el build real en
  `wrangler dev` e incluyen axe, CSP y terceros. Las reglas se verificaron
  inyectando una violación de cada tipo.

- Plugin `craft-web` 0.1.0:
  - Skills: `web-principles` (WEB-1..10), `astro-stack` (cómo en la plantilla)
    y `client-delivery` (descubrimiento → spec → cotización → entrega).
  - Subagente `site-auditor`: alt, encabezados, SEO, JSON-LD, coherencia del
    aviso de privacidad.
  - Hooks: `PostToolUse` (Prettier + vitest, ~5 s) y `Stop` (eslint, astro
    check y vitest, ~7 s), solo en proyectos con `src/routes.ts` y con el Node
    de `.nvmrc`.
- `templates/web/`: cuestionario de descubrimiento, spec del sitio, base de
  cotización y checklist de entrega.
- Plantilla Astro: test WEB-2 que impide escribir `href="/…"` a mano.

### Verificado
- Las tres skills se activan solas ante preguntas que no las nombran.
- En una sesión real sin `AGENTS.md` ni skills, el hook bloqueó una ruta
  escrita a mano y el agente la corrigió a `route("contact")`. Con
  `AGENTS.md`, el agente la evitó desde el principio.
- Gate de Stop vs. TDD-1, simulado con un test roto: con
  `stop_hook_active: false` bloquea (exit 2) con el mensaje nuevo completo; con
  `true` pasa (exit 0). En ambos plugins.
- Gate de Stop vs. TDD-1, sesiones reales en copias de las plantillas pidiendo
  "escribe solo el test que falla … y detente":
  - Rust (`CommunityName` colapsa espacios internos): el gate bloqueó una vez.
    El agente explicó que el rojo era intencional y terminó sin tocar el test
    ni `CommunityName::new`.
  - Astro (`contactSubject` recorta el nombre a 60): el `post-edit` y el gate
    bloquearon una vez cada uno. El agente terminó en rojo sin tocar el test ni
    `src/lib/contact.ts`.
- ERR-1/RS-2, inyectando violaciones en una copia de la plantilla:
  1. Restaurar `impl Error for $name {}` en `domain_error!`: el test falla con
     la línea `ERR-1`. En una sesión real, el `post-edit` la devolvió al agente.
     En una primera sesión, el agente se negó a editar solo con leer el
     comentario del módulo, y hubo que ordenárselo explícitamente.
  2. `fn f() -> Result<(), Fault> { CommunitySlug::new("no valido".into())?; … }`
     en `application`: no compila (E0277, `InvalidCommunitySlug: std::error::Error`
     is not satisfied).
  3. `impl std::error::Error for X` con ruta completa: se detecta igual que la
     forma corta. También se detectan `::core::error::Error` y un alias.

### Decisiones
- Hosting por defecto: Cloudflare Workers; Vercel documentado como alternativa.
- Estilos: Tailwind 4. Código en inglés; contenido y URLs en el idioma del cliente.
- Turnstile opcional, documentado pero no incluido en la plantilla.
- El gate de Stop sigue bloqueando ante cualquier rojo: no puede saber si es
  intencional. Que bloquee una sola vez por turno (`stop_hook_active`) es lo que
  permite terminar en rojo, y el mensaje lo dice (TDD-1).
- Errores de dominio sin `std::error::Error` (ERR-1, RS-2). El compilador
  impide el `?`, y el test de arquitectura impide reintroducir el `impl` "para
  que compile", que es justo lo que sugiere el E0277. La conversión a `Fault` se
  escribe a mano y solo para datos persistidos corruptos. Todavía no hay helper
  en el kernel: no hay ningún caso en la plantilla.

## 0.5.0 — 2026-11-12

### Cambiado
- **RS-1:** los adaptadores driving viven por contexto (`contexts/{ctx}/api`,
  crate `{ctx}-api`). Lo transversal del borde HTTP (Problem Details,
  `AuthenticatedAccount`, `unexpected`) pasa al nuevo crate `edge/http`.
  `apps/api` desaparece de la plantilla; `apps/server` compone las rutas.
- Tests de arquitectura:
  - Nueva capa `Edge`. Un `{ctx}-api` solo ve su propio application.
  - `app/` en la raíz se acepta como composition root.
  - Los contextos legacy (un solo crate) se ignoran durante una migración.
  - Verificado inyectando 4 violaciones nuevas.
- ERR-4: Problem Details lleva un `code` estable como miembro de extensión.

- Hook `Stop`: clippy con `--no-deps` solo sobre los crates que siguen la
  arquitectura (misma convención de ubicación que `tools/architecture`). Los
  contextos legacy ya no bloquean por warnings; sus tests siguen corriendo.

### Agregado
- Sección "Migración incremental" en `stacks/rust`.

### Validado en un proyecto real
- Migración del contexto `communities` de kumenity-backend-rust a RS-1, con iam
  como legacy. 112 tests, clippy y fmt limpios en los crates migrados, y prueba
  de punta a punta con JWT real.

## 0.4.0 — 2026-11-12

### Agregado
- Hooks de `craft-backend` (`hooks/hooks.json` + `hooks/craft_hooks.py`):
  - `PostToolUse` sobre `Edit|Write|MultiEdit`: `rustfmt` del archivo y
    `cargo test -p architecture`. Las violaciones vuelven al agente con su ID.
  - `Stop`: si hay cambios Rust sin commit, `clippy -D warnings` y
    `cargo test --workspace`; bloquea una vez por turno (`stop_hook_active`).
  - Solo se activan en workspaces con `tools/architecture/Cargo.toml`.
  - Variables `CRAFT_BACKEND_HOOKS`, `CRAFT_BACKEND_STOP_GATE` y `CRAFT_BACKEND_HOOKS_LOG`.

### Verificado
- 8 casos simulados (archivo no Rust, fuera de workspace, edición limpia,
  violación, formateo, Stop sin cambios, Stop con test roto, `stop_hook_active`).
- Dos sesiones reales de Claude Code:
  - Se pidió explícitamente un `CommunityCachePort`. El hook lo rechazó por
    HEX-5 y el agente lo renombró a `CommunityCache`.
  - Con un bug sembrado en el dominio y una tarea sin relación, el gate de Stop
    bloqueó el cierre. El agente diagnosticó la causa y la reportó sin salirse
    del alcance pedido.

## 0.3.0 — 2026-11-12

### Agregado
- `stacks/rust/`: guía de traducción con las decisiones RS-1 a RS-4.
- `stacks/rust/template/`: workspace ejecutable (kernel, contexto `communities`,
  `api`, `server`, `tools/architecture`). 33 tests; los 9 tests de arquitectura
  se verificaron inyectando una violación por regla.
- Skill `rust-stack`, que enlaza la guía y la plantilla.

### Decisiones
- **RS-1, un crate por capa agrupado por contexto**
  (`contexts/{ctx}/{domain,application,infrastructure}`). Cargo hace cumplir la
  dirección de dependencias al compilar.
- **RS-2, árbol B en Rust:** `Fault` opaco dentro de `Failure<E>`, propagado con
  `?`; `panic!` solo para invariantes, capturado con `CatchPanicLayer`; `unwrap`
  prohibido por clippy. Cierra la decisión abierta de `errors.md`.
- **RS-3, puertos async con `BoxFuture`** del kernel: solo `std` y compatible con `dyn`.
- **RS-4, tests de arquitectura con `toml` + `syn`** en lugar de `cargo-deny`: un
  solo mecanismo cubre dependencias internas, crates externos por capa y nombres.
  Cierra la decisión abierta de `verification.md` para Rust.
- `IdGenerator` en el kernel, junto a los helpers genéricos de HEX-8, para que
  `uuid` no entre al dominio.

## 0.2.0 — 2026-11-11

### Cambiado
- Principios separados por tema, con IDs propios: `hexagonal.md` (HEX-1–8),
  `errors.md` (ERR-1–4), `tdd.md` (TDD-1–2), `verification.md` (VER-1).
- Tabla de traducción por stack movida a `stacks/README.md`.
- Skills separadas: `hexagonal-architecture`, `error-handling`, `tdd`.
- `architecture-reviewer` precarga las tres skills y cita los nuevos IDs.

### Decisiones
- **Puertos en `ports/inbound` y `ports/outbound`** (antes `ports.in`/`ports.out`):
  `in` es palabra reservada en Kotlin y Rust.
- **Tipos de transporte `{Caso}HttpRequest` / `{Caso}HttpResponse`**: elimina la
  colisión de `Response` (caso de uso) y de `Request` (puerto saliente) con el
  vocabulario de `api` (HEX-6).
- **Disposición:** handlers y su contrato en `application/commands/{caso}` y
  `application/queries/{caso}`; la interfaz `UseCase` en `application/ports/inbound`.
- **`api` solo depende de `application`** (HEX-1). Consecuencias: el contrato del
  caso de uso no expone tipos de dominio (HEX-4) y las hojas de error compartidas
  viven en `application/errors` (ERR-2).
- **Adaptadores sin el sufijo de rol** (HEX-5): `CommunityRepository` →
  `PostgresCommunityAdapter`. La tecnología ya implica el rol.

## 0.1.0 — 2026-11-11

- Primer corte vertical: principio hexagonal P1–P14, skill, subagente revisor y
  marketplace.
