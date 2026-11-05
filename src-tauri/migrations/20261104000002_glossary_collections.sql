CREATE TABLE glossary_collections (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    entries_json TEXT NOT NULL DEFAULT '[]',
    revision INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE book_glossaries (
    library_id TEXT NOT NULL REFERENCES packages(library_id) ON DELETE CASCADE,
    collection_id TEXT NOT NULL REFERENCES glossary_collections(id) ON DELETE CASCADE,
    priority INTEGER NOT NULL,
    PRIMARY KEY (library_id, collection_id)
);
CREATE INDEX book_glossaries_priority ON book_glossaries(library_id, priority);

-- Preserve existing AI references as an independently reusable collection.
INSERT INTO glossary_collections(id, name, entries_json)
SELECT 'legacy:' || p.library_id, p.title || ' · 原术语表',
    json_group_array(json_object('id', 'legacy:' || t.id, 'term', t.term,
        'reading', t.reading, 'gloss', t.gloss, 'note', t.note))
FROM packages p JOIN book_terms t ON t.library_id = p.library_id
GROUP BY p.library_id;
INSERT INTO book_glossaries(library_id, collection_id, priority)
SELECT substr(id, 8), id, 0 FROM glossary_collections WHERE id LIKE 'legacy:%';
