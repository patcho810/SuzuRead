//! 每书一条续读记录。句子/脚注中的 UTF-16 位置不随字号和分页变化。
//! 旧版本的块内滚动比例保留供兼容读取。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::Result;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum ReadingTextKind {
    #[default]
    Source,
    Translation,
}

/// 一条续读记录。`camelCase` 序列化以贴合前端约定。
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ReadingProgress {
    pub library_id: String,
    pub chapter_id: String,
    /// 章内块锚点；可能为空（仅记到章）。
    pub block_id: Option<String>,
    /// 块在视口的滚动比例 [0,1]，用于块内细粒度回补。
    pub scroll_ratio: f64,
    pub sentence_id: Option<String>,
    pub text_offset: i64,
    pub note_id: Option<String>,
    #[serde(default)]
    pub text_kind: ReadingTextKind,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingLocation {
    pub sentence_id: Option<String>,
    pub offset: u32,
    pub note_id: Option<String>,
    #[serde(default)]
    pub text_kind: ReadingTextKind,
}

/// 保存（upsert）某包的续读位置。每包至多一行，主键冲突即覆盖。
pub async fn save(
    pool: &SqlitePool,
    library_id: &str,
    chapter_id: &str,
    block_id: Option<&str>,
    scroll_ratio: f64,
    location: Option<&ReadingLocation>,
) -> Result<()> {
    // scroll_ratio 钳到 [0,1]，防前端传入脏值。
    let ratio = scroll_ratio.clamp(0.0, 1.0);
    sqlx::query(
        "INSERT INTO reading_progress (library_id, chapter_id, block_id, scroll_ratio, sentence_id, text_offset, note_id, text_kind, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, datetime('now')) \
         ON CONFLICT(library_id) DO UPDATE SET \
           chapter_id = excluded.chapter_id, \
           block_id = excluded.block_id, \
           scroll_ratio = excluded.scroll_ratio, \
           sentence_id = excluded.sentence_id, \
           text_offset = excluded.text_offset, \
           note_id = excluded.note_id, \
           text_kind = excluded.text_kind, \
           updated_at = excluded.updated_at",
    )
    .bind(library_id)
    .bind(chapter_id)
    .bind(block_id)
    .bind(ratio)
    .bind(location.and_then(|value| value.sentence_id.as_deref()))
    .bind(location.map_or(0, |value| i64::from(value.offset)))
    .bind(location.and_then(|value| value.note_id.as_deref()))
    .bind(location.map_or(ReadingTextKind::Source, |value| value.text_kind))
    .execute(pool)
    .await?;
    Ok(())
}

/// 取某包的续读位置；从未保存过返回 `None`。
pub async fn get(pool: &SqlitePool, library_id: &str) -> Result<Option<ReadingProgress>> {
    let row: Option<ReadingProgress> = sqlx::query_as(
        "SELECT library_id, chapter_id, block_id, scroll_ratio, sentence_id, text_offset, note_id, text_kind, updated_at \
         FROM reading_progress WHERE library_id = ?",
    )
    .bind(library_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}
