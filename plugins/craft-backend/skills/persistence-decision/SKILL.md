---
name: persistence-decision
description: Decide la persistencia de un contexto delimitado (qué base, una o varias) a partir de la forma de sus agregados y produce un ADR con disparadores de reevaluación. Usar SIEMPRE, en un backend con capas domain/application/infrastructure, al elegir o cambiar la base de datos de un contexto, antes de escribir su primer adaptador de persistencia real, al evaluar una segunda base o un almacén especializado, o cuando se pida un ADR de persistencia. No escribe código.
---

# Decisión de persistencia por contexto

Fuentes:
- `references/persistence.md`: principios `PER-1` a `PER-4`, con su fundamento.
- `references/adr.md`: la plantilla del ADR que produce esta skill.

Se usa junto con `hexagonal-architecture` (puertos `Repository`, `Client` y
`UnitOfWork`, HEX-5). La implementación la guía la skill del stack, en Rust
`rust-stack`. **Esta skill decide y documenta: no escribe adaptadores.**

## Reglas que no se negocian

- **Un contexto a la vez.** La decisión y su ADR son por contexto (PER-1).
- **Por defecto, una base por contexto.** Una segunda base es una excepción
  (paso 5).
- **Entre contextos no hay relaciones de base de datos** (PER-2): ni claves
  foráneas, ni joins, ni vistas, ni tablas o colecciones compartidas, ni
  transacciones que abarquen dos contextos. **Vale igual con una base que con
  varias**: compartir el servidor no habilita relaciones. Solo se guarda la
  identidad del otro contexto.
- **No inventes datos.** Volumen, crecimiento, presupuesto u objetivos que el
  código no muestra se le preguntan al usuario. Si no los sabe, entran en el
  ADR como **supuestos** explícitos, cada uno con su disparador.

## 1. Leer el contexto

Lee el `domain` y el `application` del contexto: agregados, value objects,
invariantes, casos de uso (`commands/`, `queries/`), puertos salientes y los
eventos que emite o consume. Si el contexto todavía no tiene código, trabaja
con la descripción del usuario y dilo en el ADR.

## 2. Ficha de cada agregado

Para cada agregado, anota en el ADR (subsección "Agregados" del Contexto):

| Aspecto | Pregunta |
|---|---|
| Tamaño | ¿Qué entidades y colecciones contiene? ¿Se lee y se escribe entero? |
| Crecimiento | ¿Cada colección interna está acotada? ¿Con qué cota? |
| Invariantes | ¿Qué tiene que ser consistente de inmediato, dentro del agregado? |
| Concurrencia | ¿Cuántos escritores simultáneos tiene una misma instancia? ¿Hay contención? |
| Ciclo de vida | ¿Cómo se crea, se archiva, se borra? ¿Hay retención legal? |

**Colecciones sin límite.** Una colección que crece sin cota dentro de un
agregado (miembros de una comunidad, mensajes de un hilo, movimientos de una
cuenta) vuelve cada carga y cada escritura más caras y aumenta la contención.
Adviértelo y propone separarla en su propio agregado (`Membership`, con
`CommunityId` y `MemberId` por identidad), que mantiene sus propias
invariantes. Si una invariante parece exigir la colección entera (un cupo
máximo), dilo: o la cota existe y la colección está acotada, o la invariante
se resuelve de otra forma (un contador en el agregado, una restricción del
almacén). No lo resuelvas en silencio.

## 3. Criterios del contexto

Evalúa cada uno y escribe en el ADR qué encontraste y hacia dónde tira:

1. **Forma de los datos.** ¿Agregados que se leen y se escriben enteros
   (tira a documento), o entidades con relaciones que se recorren en varias
   direcciones (tira a relacional)?
2. **Patrones de consulta.** ¿Por identidad o clave del agregado, o
   cruzadas, con filtros arbitrarios, agregaciones y reportes? Las consultas
   cruzadas y los reportes tiran a relacional, o a un modelo de lectura
   aparte (paso 5a).
3. **Unicidad y restricciones** que la base debe garantizar (PER-3): slugs,
   correos, cupos. Lista cada una y si la base elegida la garantiza con un
   índice único o una restricción. El puerto lo devuelve como respuesta de
   un `insert` propio (PER-3), no con una lectura previa.
4. **Transacciones dentro del contexto.** ¿Algún caso de uso escribe más de
   un agregado de forma atómica? ¿Necesita outbox? Con documentos, las
   transacciones de varios documentos exigen soporte del motor (en Mongo, un
   replica set).
5. **Evolución del esquema.** ¿Qué tan seguido cambia el modelo? Migraciones
   versionadas o esquema flexible con versionado del documento: ambos tienen
   costo, nómbralo.
6. **Volumen y escalado esperado**, con los supuestos escritos como tales
   ("suponemos ≤ 50 000 comunidades y ≤ 200 escrituras/minuto el primer
   año").
7. **Costo operativo.** Hosting, respaldos, monitoreo, conocimiento del
   equipo, un contenedor más en los tests y en CI.

**Objetivos que no vienen del dominio.** Aprender una tecnología, servir de
caso de estudio o prepararse para un crecimiento previsto son razones
válidas, si el usuario las da. Van en su propia sección del ADR, con su
nombre, y cada una con al menos un disparador de reevaluación ("si el
objetivo de aprendizaje se cumplió y el dominio no lo pide, se revisa").
Nunca los presentes como necesidades del dominio.

## 4. Decidir la base del contexto

Elige una base para el contexto entero con lo de los pasos 2 y 3. Si dos
agregados tiran hacia bases distintas, **no lo resuelvas en silencio**:
anótalo en la sección "Tensiones" del ADR, con lo que se acepta perder y el
disparador que la vigila, y pasa al paso 5.

## 5. Si un agregado parece necesitar otra base

Antes de admitirlo, pregunta, en este orden:

- **a) ¿Es en realidad un modelo de lectura, un registro de solo escritura,
  un índice de búsqueda o una caché?** Entonces no es un agregado: es un
  almacén especializado alimentado por los eventos del contexto. Se decide
  aparte (y puede ir en otra tecnología), pero no cambia la base de los
  agregados.
- **b) ¿Tiene un modelo y un lenguaje propios** (sus propias palabras, sus
  propias reglas, otro equipo o ritmo de cambio)? Entonces indica otro
  contexto delimitado: propón separarlo, con su propia decisión de
  persistencia.

**Solo si las dos respuestas son no**, admite la excepción por agregado, con
su propio ADR, su costo explícito
(dos módulos de infraestructura, una outbox en cada base, los dos
contenedores en los tests y en CI) y sus disparadores de reevaluación.

## 6. Lo que cruza contextos

- **Consultas** a otro contexto: un puerto `Client` en este contexto, con su
  propio lenguaje (`OwnerProfileClient`, no `AccountClient`). Lo implementa
  una capa anticorrupción del consumidor que llama al caso de uso del otro
  contexto y traduce, en un módulo de puente: del consumidor ve el puerto y
  su dominio; del proveedor, solo el contrato del caso de uso. Ningún contexto depende del otro (PER-2). La forma
  del puente en el stack la da su skill (en Rust, `rust-stack`).
- **Operaciones** que cruzan contextos: eventos de dominio, outbox en la base
  de cada contexto que emite y consumidores idempotentes. En el ADR basta con
  anotar cuáles flujos lo van a necesitar: se implementa con el primero.
- Un dato de otro contexto que este necesita tener a mano (el nombre del
  dueño) es una copia mantenida por eventos, no una relación.

## 7. Escribir el ADR

Copia `references/adr.md` a `docs/adr/<NNNN>-persistencia-<ctx>.md` (número
correlativo; mira los ADR existentes) y llénalo:

- Cabecera: `Tema` = `persistencia`, `Contextos` = `` `<ctx>` ``. Esos
  nombres los leen herramientas: no los cambies.
- Contexto: la subsección "Agregados" con la ficha del paso 2, los criterios
  del paso 3, y hechos y supuestos por separado.
- Alternativas: al menos la otra familia de base que evaluaste.
- Tensiones: las del paso 4, si las hay.
- Consecuencias: incluye lo que queda obligado (PER-2, PER-3 y PER-4) y cómo
  se verifica.
- Disparadores: **uno por cada supuesto y por cada objetivo ajeno al
  dominio**, con señal, dónde se observa, umbral y qué se revisa.

Termina mostrando al usuario la decisión, las tensiones y los supuestos que
necesitan su confirmación. El ADR queda en estado `Propuesto` hasta que lo
acepte.
