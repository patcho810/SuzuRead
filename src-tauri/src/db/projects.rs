//! `projects` 表的读写 —— 翻译工程索引。
//!
//! 主键 `project_id` 由我们生成（uuid v4）；前端只见此 id，绝不接触 `dir_path`
//! （内部磁盘路径，对齐现有安全模型）。内容真相在磁盘 `manifest.json`；DB 只冗余
//! title / lang 供列表页展示（对齐 `packages` 表冗余 title 的做法）。

use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::Result;

/// 一条工程记录 —— 返回给前端展示，**不含 dir_path**（磁盘路径前端不可见）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecord {
    pub project_id: String,
    pub title: String,
    /// 作者列表（DB 内以 JSON 文本存 `authors_json`，取出时解析）。
    pub authors: Vec<String>,
    pub source_lang: String,
    pub target_lang: String,
    pub created_at: String,
    pub updated_at: String,
}

/// 从查询行组装 `ProjectRecord`（解析 `authors_json`，丢弃 dir_path）。
fn row_to_record(row: ProjectRow) -> ProjectRecord {
    let authors = serde_json::from_str(&row.authors_json).unwrap_or_default();
    ProjectRecord {
        project_id: row.project_id,
        title: row.title,
        authors,
        source_lang: row.source_lang,
        target_lang: row.target_lang,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

/// 与表结构对应的原始行（含 authors_json + dir_path，均不直接返回前端）。
#[derive(sqlx::FromRow)]
struct ProjectRow {
    project_id: String,
    title: String,
    authors_json: String,
    source_lang: String,
    target_lang: String,
    #[allow(dead_code)]
    dir_path: String,
    created_at: String,
    updated_at: String,
}

/// 新建工程的入库参数。
pub struct NewProject {
    pub project_id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub source_lang: String,
    pub target_lang: String,
    pub dir_path: String,
}

/// 插入一条工程记录，返回其 `ProjectRecord`。
pub async fn insert(pool: &SqlitePool, project: &NewProject) -> Result<ProjectRecord> {
    let authors_json = serde_json::to_string(&project.authors).unwrap_or_else(|_| "[]".into());

    sqlx::query(
        "INSERT INTO projects \
         (project_id, title, authors_json, source_lang, target_lang, dir_path) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&project.project_id)
    .bind(&project.title)
    .bind(&authors_json)
    .bind(&project.source_lang)
    .bind(&project.target_lang)
    .bind(&project.dir_path)
    .execute(pool)
    .await?;

    get(pool, &project.project_id)
        .await?
        .ok_or_else(|| crate::error::AppError::Other("inserted project not found".into()))
}

/// 按 `project_id` 取单条记录。
pub async fn get(pool: &SqlitePool, project_id: &str) -> Result<Option<ProjectRecord>> {
    let row: Option<ProjectRow> = sqlx::query_as(
        "SELECT project_id, title, authors_json, source_lang, target_lang, \
         dir_path, created_at, updated_at \
         FROM projects WHERE project_id = ?",
    )
    .bind(project_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(row_to_record))
}

/// 列出全部工程，最近更新在前。
pub async fn list(pool: &SqlitePool) -> Result<Vec<ProjectRecord>> {
    let rows: Vec<ProjectRow> = sqlx::query_as(
        "SELECT project_id, title, authors_json, source_lang, target_lang, \
         dir_path, created_at, updated_at \
         FROM projects ORDER BY updated_at DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_record).collect())
}

/// 取工程在内部存储中的目录路径（供命令层解析，前端不可见）。
pub async fn dir_path(pool: &SqlitePool, project_id: &str) -> Result<Option<String>> {
    let path: Option<String> =
        sqlx::query_scalar("SELECT dir_path FROM projects WHERE project_id = ?")
            .bind(project_id)
            .fetch_optional(pool)
            .await?;
    Ok(path)
}

/// 更新最近修改时间（保存章节 / 编辑态后调用）。
pub async fn touch_updated(pool: &SqlitePool, project_id: &str) -> Result<()> {
    sqlx::query("UPDATE projects SET updated_at = datetime('now') WHERE project_id = ?")
        .bind(project_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// 受控地更新元信息（标题 / 作者 / 语言），顺带刷新 updated_at。
pub async fn update_meta(
    pool: &SqlitePool,
    project_id: &str,
    title: &str,
    authors: &[String],
    source_lang: &str,
    target_lang: &str,
) -> Result<()> {
    let authors_json = serde_json::to_string(authors).unwrap_or_else(|_| "[]".into());
    sqlx::query(
        "UPDATE projects SET \
           title = ?, authors_json = ?, source_lang = ?, target_lang = ?, \
           updated_at = datetime('now') \
         WHERE project_id = ?",
    )
    .bind(title)
    .bind(&authors_json)
    .bind(source_lang)
    .bind(target_lang)
    .bind(project_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// 删除一条工程记录，返回其内部存储目录路径（供调用方删目录）。
pub async fn delete(pool: &SqlitePool, project_id: &str) -> Result<Option<String>> {
    let path = dir_path(pool, project_id).await?;
    sqlx::query("DELETE FROM projects WHERE project_id = ?")
        .bind(project_id)
        .execute(pool)
        .await?;
    Ok(path)
}
