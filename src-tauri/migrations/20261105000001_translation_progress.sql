-- Source/translation offsets use different coordinate spaces. Existing positions are source.
ALTER TABLE reading_progress ADD COLUMN text_kind TEXT NOT NULL DEFAULT 'source'
    CHECK (text_kind IN ('source', 'translation'));
