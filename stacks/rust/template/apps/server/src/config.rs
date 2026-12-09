//! Configuración del proceso, leída una vez al arrancar.

use std::fmt;

const DEFAULT_BIND_ADDRESS: &str = "127.0.0.1:3000";

/// Sin `Debug`: lleva un secreto (ERR-4).
pub struct Config {
    pub bind_address: String,
    /// Clave HS256 de los tokens de acceso. Obligatoria: sin ella no hay
    /// manera de verificar a nadie, y un valor por defecto sería un secreto
    /// versionado.
    pub jwt_secret: Vec<u8>,
    /// Dónde persiste `communities` (`COMMUNITIES_STORE`). Obligatoria, sin
    /// valor por defecto: producción no termina en memoria sin que nadie lo
    /// note.
    pub communities_store: Store,
}

/// Almacén de un contexto. Sin `Debug`: la URL lleva la credencial de la base
/// (ERR-4); los tests afirman con `matches!`.
pub enum Store {
    Memory,
    Postgres { url: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Missing(&'static str),
    /// La variable existe pero su valor no es uno de los admitidos.
    Invalid(&'static str),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "falta la variable {name}"),
            Self::Invalid(name) => write!(f, "valor no admitido en la variable {name}"),
        }
    }
}

impl Config {
    /// `lookup` es `std::env::var` en producción; los tests pasan un mapa.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let jwt_secret = lookup("JWT_SECRET")
            .filter(|secret| !secret.trim().is_empty())
            .ok_or(ConfigError::Missing("JWT_SECRET"))?;

        let communities_store = match lookup("COMMUNITIES_STORE").as_deref() {
            None => return Err(ConfigError::Missing("COMMUNITIES_STORE")),
            Some("memory") => Store::Memory,
            Some("postgres") => Store::Postgres {
                url: lookup("COMMUNITIES_DATABASE_URL")
                    .filter(|url| !url.trim().is_empty())
                    .ok_or(ConfigError::Missing("COMMUNITIES_DATABASE_URL"))?,
            },
            Some(_) => return Err(ConfigError::Invalid("COMMUNITIES_STORE")),
        };

        Ok(Self {
            bind_address: lookup("BIND_ADDRESS").unwrap_or_else(|| DEFAULT_BIND_ADDRESS.into()),
            jwt_secret: jwt_secret.into_bytes(),
            communities_store,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(vars: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::from_lookup(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn requires_the_jwt_secret() {
        assert_eq!(config(&[]).err(), Some(ConfigError::Missing("JWT_SECRET")));
        assert_eq!(
            config(&[("JWT_SECRET", "  ")]).err(),
            Some(ConfigError::Missing("JWT_SECRET"))
        );
    }

    #[test]
    fn defaults_the_bind_address() {
        let config = config(&[("JWT_SECRET", "s3cret"), ("COMMUNITIES_STORE", "memory")])
            .expect("configuración válida");

        assert_eq!(config.bind_address, DEFAULT_BIND_ADDRESS);
        assert_eq!(config.jwt_secret, b"s3cret");
    }

    /// Sin valor por defecto: producción no termina en memoria sin que nadie
    /// lo note (README del stack, «Persistencia»).
    #[test]
    fn requires_the_communities_store() {
        assert_eq!(
            config(&[("JWT_SECRET", "s3cret")]).err(),
            Some(ConfigError::Missing("COMMUNITIES_STORE"))
        );
        assert_eq!(
            config(&[("JWT_SECRET", "s3cret"), ("COMMUNITIES_STORE", "mysql")]).err(),
            Some(ConfigError::Invalid("COMMUNITIES_STORE"))
        );
    }

    #[test]
    fn memory_store_needs_nothing_else() {
        let config = config(&[("JWT_SECRET", "s3cret"), ("COMMUNITIES_STORE", "memory")])
            .expect("configuración válida");

        assert!(matches!(config.communities_store, Store::Memory));
    }

    /// `Store` no deriva `Debug`: la URL lleva la credencial (ERR-4).
    #[test]
    fn postgres_store_requires_its_url() {
        let vars = [("JWT_SECRET", "s3cret"), ("COMMUNITIES_STORE", "postgres")];
        assert_eq!(
            config(&vars).err(),
            Some(ConfigError::Missing("COMMUNITIES_DATABASE_URL"))
        );

        let config = config(&[
            ("JWT_SECRET", "s3cret"),
            ("COMMUNITIES_STORE", "postgres"),
            ("COMMUNITIES_DATABASE_URL", "postgres://db/communities"),
        ])
        .expect("configuración válida");

        assert!(matches!(
            config.communities_store,
            Store::Postgres { ref url } if url == "postgres://db/communities"
        ));
    }
}
