//! `packages` 表的读写。
//!
//! 主键 `library_id` 由我们生成（uuid v4）；`.srpkg` 是不可信输入，manifest 里的
//! `package_id` 仅作来源标识存 `manifest_package_id`。`checksum`（sha256）用于去重：
//! 同一份包内容无论来自哪个路径，checksum 一致即视为同一包。

use serde::Serialize;
use sqlx::SqlitePool;

use crate::error::Result;

/// 一条书架记录 —— 返回给前端展示，不含正文。
#[derive(Debug, Clone, Serialize)]
pub struct PackageRecord {
    pub library_id: String,
    pub manifest_package_id: Option<String>,
    pub title: String,
    /// 作者列表（DB 内以 JSON 文本存 `authors_json`，取出时解析）。
    pub authors: Vec<String>,
    pub source_lang: String,
    pub target_lang: String,
    /// 封面在内部存储中的相对标识；MVP 暂不提取，恒为 None。
    pub cover_blob_path: Option<String>,
    pub added_at: String,
    pub last_opened_at: Option<String>,
}

/// 从查询行组装 `PackageRecord`（解析 `authors_json`）。
fn row_to_record(row: PackageRow) -> PackageRecord {
    let authors = serde_json::from_str(&row.authors_json).unwrap_or_default();
    PackageRecord {
        library_id: row.library_id,
        manifest_package_id: row.manifest_package_id,
        title: row.title,
        authors,
        source_lang: row.source_lang,
        target_lang: row.target_lang,
        cover_blob_path: row.cover_blob_path,
        added_at: row.added_at,
        last_opened_at: row.last_opened_at,
    }
}

/// 与表结构对应的原始行。
#[derive(sqlx::FromRow)]
struct PackageRow {
    library_id: String,
    manifest_package_id: Option<String>,
    title: String,
    authors_json: String,
    source_lang: String,
    target_lang: String,
    cover_blob_path: Option<String>,
    added_at: String,
    last_opened_at: Option<String>,
}

/// 新增包的入库参数。
pub struct NewPackage {
    pub library_id: String,
    pub manifest_package_id: Option<String>,
    pub file_path: String,
    pub title: String,
    pub authors: Vec<String>,
    pub source_lang: String,
    pub target_lang: String,
    pub checksum: String,
}

/// 按 checksum 查已存在的包（去重用）。命中返回其记录。
pub async fn find_by_checksum(pool: &SqlitePool, checksum: &str) -> Result<Option<PackageRecord>> {
    let row: Option<PackageRow> = sqlx::query_as(
        "SELECT library_id, manifest_package_id, title, authors_json, source_lang, \
         target_lang, cover_blob_path, added_at, last_opened_at \
         FROM packages WHERE checksum = ?",
    )
    .bind(checksum)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(row_to_record))
}

/// 插入一条包记录，返回其 `PackageRecord`。
pub async fn insert(pool: &SqlitePool, pkg: &NewPackage) -> Result<PackageRecord> {
    let authors_json = serde_json::to_string(&pkg.authors).unwrap_or_else(|_| "[]".into());

    sqlx::query(
        "INSERT INTO packages \
         (library_id, manifest_package_id, file_path, title, authors_json, \
          source_lang, target_lang, checksum) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&pkg.library_id)
    .bind(&pkg.manifest_package_id)
    .bind(&pkg.file_path)
    .bind(&pkg.title)
    .bind(&authors_json)
    .bind(&pkg.source_lang)
    .bind(&pkg.target_lang)
    .bind(&pkg.checksum)
    .execute(pool)
    .await?;

    get(pool, &pkg.library_id)
        .await?
        .ok_or_else(|| crate::error::AppError::Other("inserted package not found".into()))
}

/// 按 `library_id` 取单条记录。
pub async fn get(pool: &SqlitePool, library_id: &str) -> Result<Option<PackageRecord>> {
    let row: Option<PackageRow> = sqlx::query_as(
        "SELECT library_id, manifest_package_id, title, authors_json, source_lang, \
         target_lang, cover_blob_path, added_at, last_opened_at \
         FROM packages WHERE library_id = ?",
    )
    .bind(library_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(row_to_record))
}

/// 列出全部包，最近打开的在前（从未打开的按导入时间）。
pub async fn list(pool: &SqlitePool) -> Result<Vec<PackageRecord>> {
    let rows: Vec<PackageRow> = sqlx::query_as(
        "SELECT library_id, manifest_package_id, title, authors_json, source_lang, \
         target_lang, cover_blob_path, added_at, last_opened_at \
         FROM packages ORDER BY COALESCE(last_opened_at, added_at) DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(row_to_record).collect())
}

/// 取包在内部存储中的文件路径（供运行时读取，前端不可见）。
pub async fn file_path(pool: &SqlitePool, library_id: &str) -> Result<Option<String>> {
    let path: Option<String> =
        sqlx::query_scalar("SELECT file_path FROM packages WHERE library_id = ?")
            .bind(library_id)
            .fetch_optional(pool)
            .await?;
    Ok(path)
}

/// 更新最近打开时间。
pub async fn touch_last_opened(pool: &SqlitePool, library_id: &str) -> Result<()> {
    sqlx::query("UPDATE packages SET last_opened_at = datetime('now') WHERE library_id = ?")
        .bind(library_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// 删除一条包记录，返回其内部存储文件路径（供调用方删磁盘文件）。
///
/// `reading_progress` / `history` 通过外键级联或置空自动处理。
pub async fn delete(pool: &SqlitePool, library_id: &str) -> Result<Option<String>> {
    let path = file_path(pool, library_id).await?;
    sqlx::query("DELETE FROM packages WHERE library_id = ?")
        .bind(library_id)
        .execute(pool)
        .await?;
    Ok(path)
}
