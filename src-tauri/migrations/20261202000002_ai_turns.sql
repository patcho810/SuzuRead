-- The reading page's per-book AI session. One row is one exchange (question + answer):
-- a request inserts its row when it starts and later updates only that row by id, so a
-- stopped answer that finishes late can never pair with the next question, and an
-- update arriving after "clear" hits no row.
CREATE TABLE ai_turns (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id TEXT NOT NULL REFERENCES packages(library_id) ON DELETE CASCADE,
    chapter_id TEXT NOT NULL,
    -- ReadingAsk, where it was asked, and a snapshot of the source text it was about.
    ask_json TEXT NOT NULL,
    answer TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK(status IN ('pending', 'done', 'cancelled', 'error')),
    -- Paragraph references { n: block_id } resolved when the answer completed, or the error.
    meta_json TEXT,
    -- Set once the exchange has been folded into the reader's notes (phase E).
    compressed INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX ai_turns_book ON ai_turns(library_id, id);
