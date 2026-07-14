//! `reading_progress` 表的读写 —— 每包一行的续读位置。
//!
//! 记录「上次读到哪」：章节 + 章内块 + 该块在视口的滚动比例。`library_id` 外键
//! 级联删除（删包时进度一并清掉）。写入用 upsert：每包至多一行，重复保存覆盖。
//!
//! 定位精度：`block_id` 是章内稳定锚点（恢复时滚到该块），`scroll_ratio` 作为
//! 块内的细粒度回补（长块内的相对位置）。两者都缺时退化为「回到章首」。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::Result;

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
    pub updated_at: String,
}

/// 保存（upsert）某包的续读位置。每包至多一行，主键冲突即覆盖。
pub async fn save(
    pool: &SqlitePool,
    library_id: &str,
    chapter_id: &str,
    block_id: Option<&str>,
    scroll_ratio: f64,
) -> Result<()> {
    // scroll_ratio 钳到 [0,1]，防前端传入脏值。
    let ratio = scroll_ratio.clamp(0.0, 1.0);
    sqlx::query(
        "INSERT INTO reading_progress (library_id, chapter_id, block_id, scroll_ratio, updated_at) \
         VALUES (?, ?, ?, ?, datetime('now')) \
         ON CONFLICT(library_id) DO UPDATE SET \
           chapter_id = excluded.chapter_id, \
           block_id = excluded.block_id, \
           scroll_ratio = excluded.scroll_ratio, \
           updated_at = excluded.updated_at",
    )
    .bind(library_id)
    .bind(chapter_id)
    .bind(block_id)
    .bind(ratio)
    .execute(pool)
    .await?;
    Ok(())
}

/// 取某包的续读位置；从未保存过返回 `None`。
pub async fn get(pool: &SqlitePool, library_id: &str) -> Result<Option<ReadingProgress>> {
    let row: Option<ReadingProgress> = sqlx::query_as(
        "SELECT library_id, chapter_id, block_id, scroll_ratio, updated_at \
         FROM reading_progress WHERE library_id = ?",
    )
    .bind(library_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}
