-- SuzuRead 初始 schema。
-- 由 sqlx::migrate!("./migrations") 在启动时自动执行。
-- 说明见计划 "SQLite Schema" 一节。

-- 已导入的 .srpkg 包。
-- 主键 library_id 由我们生成（uuid v4）；manifest 里的 package_id 不可信，
-- 仅作来源标识存 manifest_package_id。checksum(sha256) 用于去重。
CREATE TABLE IF NOT EXISTS packages (
    library_id           TEXT PRIMARY KEY NOT NULL,
    manifest_package_id  TEXT,
    file_path            TEXT NOT NULL,
    title                TEXT NOT NULL,
    authors_json         TEXT NOT NULL DEFAULT '[]',
    source_lang          TEXT NOT NULL,
    target_lang          TEXT NOT NULL,
    cover_blob_path      TEXT,
    checksum             TEXT NOT NULL,
    added_at             TEXT NOT NULL DEFAULT (datetime('now')),
    last_opened_at       TEXT
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_packages_checksum ON packages (checksum);

-- 阅读续读位置，每包一行。
CREATE TABLE IF NOT EXISTS reading_progress (
    library_id   TEXT PRIMARY KEY NOT NULL
                 REFERENCES packages (library_id) ON DELETE CASCADE,
    chapter_id   TEXT NOT NULL,
    block_id     TEXT,
    scroll_ratio REAL NOT NULL DEFAULT 0,
    updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
);

-- 查询 / 翻译历史。
CREATE TABLE IF NOT EXISTS history (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    kind         TEXT NOT NULL,              -- word | sentence
    text         TEXT NOT NULL,
    lang         TEXT NOT NULL,
    context      TEXT,
    translation  TEXT,
    provider_id  TEXT,
    model        TEXT,
    library_id   TEXT REFERENCES packages (library_id) ON DELETE SET NULL,
    chapter_id   TEXT,
    block_id     TEXT,
    created_at   TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_history_library ON history (library_id);
CREATE INDEX IF NOT EXISTS idx_history_created ON history (created_at);

-- 词汇表 —— 学习模块用；MVP 仅建表。
CREATE TABLE IF NOT EXISTS vocabulary (
    id                    INTEGER PRIMARY KEY AUTOINCREMENT,
    term                  TEXT NOT NULL,
    lemma                 TEXT,
    lang                  TEXT NOT NULL,
    definition            TEXT,
    phonetic              TEXT,
    first_seen_history_id INTEGER REFERENCES history (id) ON DELETE SET NULL,
    review_count          INTEGER NOT NULL DEFAULT 0,
    ease                  REAL NOT NULL DEFAULT 2.5,
    interval_days         INTEGER NOT NULL DEFAULT 0,
    due_at                TEXT
);

-- AI 结果缓存 —— 同请求复用。
CREATE TABLE IF NOT EXISTS ai_cache (
    hash       TEXT PRIMARY KEY NOT NULL,
    result     TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- KV 兜底配置（非敏感）。
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);
