-- PER-2: como diesel, en un directorio: también se lee.
CREATE TABLE roles (id TEXT PRIMARY KEY, community_id TEXT REFERENCES communities(id));
