ALTER TABLE installed_dictionaries
ADD COLUMN resource_kind TEXT NOT NULL DEFAULT 'tokenizer'
CHECK (resource_kind IN ('tokenizer', 'lexicon'));

CREATE INDEX IF NOT EXISTS idx_installed_dictionaries_language_kind
ON installed_dictionaries (language, resource_kind, installed_at DESC);
