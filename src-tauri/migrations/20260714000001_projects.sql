-- 翻译工程索引表。
-- 由 sqlx::migrate!("./migrations") 在启动时自动执行（时间戳 > 既有 init）。
--
-- DB 只做「工程索引」（列表页用）；内容真相在磁盘 <dir_path>/manifest.json +
-- content/*.json + editor.json。title / lang 冗余进 DB 让列表页无需读每个 manifest
-- （对齐 packages 表冗余 title 的做法）。
--
-- project_id 由我们生成（uuid v4），前端只见此 id；dir_path 是内部磁盘路径，
-- 前端不可见，仅命令层解析用。
CREATE TABLE IF NOT EXISTS projects (
    project_id   TEXT PRIMARY KEY NOT NULL,
    title        TEXT NOT NULL,
    authors_json TEXT NOT NULL DEFAULT '[]',
    source_lang  TEXT NOT NULL,
    target_lang  TEXT NOT NULL,
    dir_path     TEXT NOT NULL,          -- 前端不可见，命令层解析用
    created_at   TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
);
