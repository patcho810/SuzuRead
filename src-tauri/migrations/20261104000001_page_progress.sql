-- Text addresses remain stable when the reader changes font size or page geometry.
ALTER TABLE reading_progress ADD COLUMN sentence_id TEXT;
ALTER TABLE reading_progress ADD COLUMN text_offset INTEGER NOT NULL DEFAULT 0;
ALTER TABLE reading_progress ADD COLUMN note_id TEXT;
