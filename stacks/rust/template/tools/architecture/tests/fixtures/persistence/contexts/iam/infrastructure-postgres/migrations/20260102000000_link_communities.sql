-- PER-2: `communities` es de otro contexto.
ALTER TABLE accounts ADD COLUMN community_id TEXT REFERENCES communities(id);
