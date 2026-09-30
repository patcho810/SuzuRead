-- 用户修订独立于只读书包；以应用分配的 library_id 隔离，删除书籍时一并清理。
CREATE TABLE book_terms (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id TEXT NOT NULL REFERENCES packages(library_id) ON DELETE CASCADE,
    term TEXT NOT NULL,
    reading TEXT,
    gloss TEXT NOT NULL DEFAULT '',
    note TEXT,
    UNIQUE(library_id, term)
);

CREATE TABLE reading_corrections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id TEXT NOT NULL REFERENCES packages(library_id) ON DELETE CASCADE,
    chapter_id TEXT NOT NULL,
    sentence_id TEXT NOT NULL,
    start_utf16 INTEGER NOT NULL CHECK(start_utf16 >= 0),
    end_utf16 INTEGER NOT NULL CHECK(end_utf16 > start_utf16),
    surface TEXT NOT NULL,
    reading TEXT NOT NULL,
    UNIQUE(library_id, chapter_id, sentence_id, start_utf16, end_utf16)
);
