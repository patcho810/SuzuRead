-- Runtime-installed language resources. Paths are Rust-only and never exposed to the frontend.
CREATE TABLE IF NOT EXISTS installed_dictionaries (
    dictionary_id TEXT PRIMARY KEY NOT NULL,
    language      TEXT NOT NULL,
    engine        TEXT NOT NULL,
    version       TEXT NOT NULL,
    dir_path      TEXT NOT NULL,
    sha256        TEXT NOT NULL,
    size_bytes    INTEGER NOT NULL,
    installed_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_installed_dictionaries_language
    ON installed_dictionaries (language);
