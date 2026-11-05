CREATE TABLE ai_workflows (
    project_id TEXT NOT NULL REFERENCES projects(project_id) ON DELETE CASCADE,
    chapter_file TEXT NOT NULL,
    payload TEXT NOT NULL,
    PRIMARY KEY (project_id, chapter_file)
);
