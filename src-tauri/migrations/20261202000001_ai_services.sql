-- Several AI services instead of one. API keys stay in the system keyring, keyed by id.
-- The old single configuration is moved into the 'default' row at startup (Rust side).
CREATE TABLE ai_services (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    base_url TEXT NOT NULL,
    model TEXT NOT NULL,
    no_auth INTEGER NOT NULL DEFAULT 0,
    context_chars INTEGER NOT NULL DEFAULT 32000,
    position INTEGER NOT NULL
);
