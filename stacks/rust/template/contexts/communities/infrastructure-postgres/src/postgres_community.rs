use communities_application::ports::outbound::CommunityRepository;
use communities_application::ports::outbound::dtos::CommunityInsertion;
use communities_domain::Community;
use communities_domain::value_objects::{CommunityId, CommunityName, CommunitySlug, OwnerId};
use kernel::{BoxFuture, Fault};
use sqlx::postgres::{PgPool, PgPoolOptions, PgRow};
use sqlx::{FromRow, Row};

/// Nombre del índice único del slug (migración `create_communities`): su
/// violación es `SlugTaken`; cualquier otra, `Fault` (PER-3).
const SLUG_KEY: &str = "communities_slug_key";

/// Adaptador de `CommunityRepository` sobre PostgreSQL.
pub struct PostgresCommunityAdapter {
    pool: PgPool,
}

impl PostgresCommunityAdapter {
    /// Abre el pool y aplica las migraciones pendientes (embebidas en el
    /// binario). Un error aquí es de arranque: lo informa `main`.
    pub async fn connect(url: &str) -> Result<Self, Fault> {
        let pool = PgPoolOptions::new().connect(url).await?;
        sqlx::migrate!().run(&pool).await?;
        Ok(Self { pool })
    }
}

/// La fila, privada del adaptador: el modelo de persistencia no sale de aquí.
struct CommunityRow {
    id: String,
    owner_id: String,
    slug: String,
    name: String,
    is_public: bool,
}

impl FromRow<'_, PgRow> for CommunityRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            owner_id: row.try_get("owner_id")?,
            slug: row.try_get("slug")?,
            name: row.try_get("name")?,
            is_public: row.try_get("is_public")?,
        })
    }
}

impl CommunityRow {
    /// Reconstituye el agregado (HEX-7). Un dato que ya no pasa su value
    /// object es un dato corrupto: árbol B, sin el valor en el mensaje (ERR-4).
    fn into_community(self) -> Result<Community, Fault> {
        let slug = CommunitySlug::new(self.slug)
            .map_err(|_| Fault::new("dato corrupto: slug persistido inválido"))?;
        let name = CommunityName::new(self.name)
            .map_err(|_| Fault::new("dato corrupto: nombre persistido inválido"))?;
        Ok(Community::restore(
            CommunityId::new(self.id),
            OwnerId::new(self.owner_id),
            slug,
            name,
            self.is_public,
        ))
    }
}

impl CommunityRepository for PostgresCommunityAdapter {
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a CommunitySlug,
    ) -> BoxFuture<'a, Result<Option<Community>, Fault>> {
        Box::pin(async move {
            let row: Option<CommunityRow> = sqlx::query_as(
                "SELECT id, owner_id, slug, name, is_public FROM communities WHERE slug = $1",
            )
            .bind(slug.as_str())
            .fetch_optional(&self.pool)
            .await?;
            row.map(CommunityRow::into_community).transpose()
        })
    }

    fn insert<'a>(
        &'a self,
        community: &'a Community,
    ) -> BoxFuture<'a, Result<CommunityInsertion, Fault>> {
        Box::pin(async move {
            let outcome = sqlx::query(
                "INSERT INTO communities (id, owner_id, slug, name, is_public) \
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(community.id().as_str())
            .bind(community.owner().as_str())
            .bind(community.slug().as_str())
            .bind(community.name().as_str())
            .bind(community.is_public())
            .execute(&self.pool)
            .await;
            match outcome {
                Ok(_) => Ok(CommunityInsertion::Inserted),
                // El índice del slug respondió: éxito del puerto (ERR-3).
                Err(sqlx::Error::Database(error)) if error.constraint() == Some(SLUG_KEY) => {
                    Ok(CommunityInsertion::SlugTaken)
                }
                // La clave primaria (un id repetido) o cualquier otra falla.
                Err(error) => Err(error.into()),
            }
        })
    }

    /// Actualiza la comunidad con el mismo id; con uno desconocido no cambia
    /// ninguna fila. El slug no cambia en una actualización.
    fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            sqlx::query(
                "UPDATE communities SET owner_id = $2, name = $3, is_public = $4 WHERE id = $1",
            )
            .bind(community.id().as_str())
            .bind(community.owner().as_str())
            .bind(community.name().as_str())
            .bind(community.is_public())
            .execute(&self.pool)
            .await?;
            Ok(())
        })
    }
}
