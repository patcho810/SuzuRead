-- 保留旧查询记录，补充工程来源、定位与幂等写入标识。
ALTER TABLE history ADD COLUMN request_key TEXT;
ALTER TABLE history ADD COLUMN origin TEXT NOT NULL DEFAULT 'ai';
ALTER TABLE history ADD COLUMN phonetic TEXT;
ALTER TABLE history ADD COLUMN project_id TEXT REFERENCES projects (project_id) ON DELETE SET NULL;
ALTER TABLE history ADD COLUMN source_title TEXT;
ALTER TABLE history ADD COLUMN chapter_title TEXT;
ALTER TABLE history ADD COLUMN chapter_file TEXT;
ALTER TABLE history ADD COLUMN sentence_id TEXT;
CREATE UNIQUE INDEX idx_history_request_key ON history (request_key);
CREATE INDEX idx_history_kind_id ON history (kind, id DESC);
