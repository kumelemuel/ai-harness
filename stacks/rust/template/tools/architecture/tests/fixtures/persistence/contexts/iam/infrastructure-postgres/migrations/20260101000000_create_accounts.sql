-- Propias: `sessions` referencia `accounts`, que crea este mismo contexto.
-- Un comentario no cuenta: REFERENCES communities(id)
/* Tampoco uno de bloque: REFERENCES communities (id) */
CREATE TABLE accounts (id TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES public.accounts (id)
);
CREATE UNLOGGED TABLE "Cache" (id TEXT PRIMARY KEY, session_id TEXT REFERENCES sessions(id));
CREATE TABLE audit (id TEXT PRIMARY KEY, cache_id TEXT REFERENCES cache (id));
