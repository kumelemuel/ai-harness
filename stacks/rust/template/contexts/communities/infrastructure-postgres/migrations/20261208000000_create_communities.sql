-- Comunidades de `communities` (PER-1: docs/adr/0001-persistencia-communities.md).
-- `owner_id` es la identidad de una cuenta de `iam`: sin clave foránea hacia
-- otro contexto (PER-2). El índice único del slug tiene nombre propio: el
-- adaptador traduce su violación a `CommunityInsertion::SlugTaken` (PER-3).
CREATE TABLE communities (
    id        TEXT    PRIMARY KEY,
    owner_id  TEXT    NOT NULL,
    slug      TEXT    NOT NULL,
    name      TEXT    NOT NULL,
    is_public BOOLEAN NOT NULL,
    CONSTRAINT communities_slug_key UNIQUE (slug)
);
