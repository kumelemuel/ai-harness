-- Propias: `sessions` referencia `accounts`, que crea este mismo contexto.
CREATE TABLE accounts (id TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts (id)
);
