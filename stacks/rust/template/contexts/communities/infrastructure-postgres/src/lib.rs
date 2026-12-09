//! Persistencia de `communities` en PostgreSQL (PER-4).

mod postgres_community;

pub use postgres_community::PostgresCommunityAdapter;
