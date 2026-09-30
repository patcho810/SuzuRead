-- packages remains the stable identity backing progress, history and reading corrections.
-- A project is the editable content of a book, never a second user-visible book.
CREATE TABLE books (
    book_id TEXT PRIMARY KEY REFERENCES packages(library_id) ON DELETE CASCADE,
    project_id TEXT UNIQUE REFERENCES projects(project_id) ON DELETE RESTRICT,
    source_format TEXT NOT NULL DEFAULT 'srpkg',
    word_mode TEXT NOT NULL DEFAULT 'auto' CHECK(word_mode IN ('auto', 'sentence'))
);
INSERT INTO books(book_id) SELECT library_id FROM packages;
