//! 阅读页每本书的 AI 会话（`ai_turns`）。一问一答一行：开始时插入，结束时只按 id 更新这一行。

use sqlx::{SqliteConnection, SqlitePool};

use crate::error::Result;

pub struct TurnRow {
    pub id: i64,
    pub chapter_id: String,
    pub ask_json: String,
    pub answer: String,
    pub status: String,
    pub meta_json: Option<String>,
    pub compressed: bool,
    pub created_at: String,
}

type Row = (
    i64,
    String,
    String,
    String,
    String,
    Option<String>,
    bool,
    String,
);

fn from_row(
    (id, chapter_id, ask_json, answer, status, meta_json, compressed, created_at): Row,
) -> TurnRow {
    TurnRow {
        id,
        chapter_id,
        ask_json,
        answer,
        status,
        meta_json,
        compressed,
        created_at,
    }
}

/// 新的一轮，状态 `pending`，由 `request_id` 这次请求回答；返回它的 id。
pub async fn insert(
    pool: &SqlitePool,
    library_id: &str,
    chapter_id: &str,
    ask_json: &str,
    request_id: &str,
) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "INSERT INTO ai_turns (library_id, chapter_id, ask_json, meta_json) \
         VALUES (?, ?, ?, json_object('requestId', ?)) RETURNING id",
    )
    .bind(library_id)
    .bind(chapter_id)
    .bind(ask_json)
    .bind(request_id)
    .fetch_one(pool)
    .await?)
}

/// 重试：清空回答、改回 `pending`，改由 `request_id` 回答；返回这一轮的提问，
/// 这一轮已不存在时返回 `None`。
pub async fn restart(
    pool: &SqlitePool,
    library_id: &str,
    id: i64,
    request_id: &str,
) -> Result<Option<String>> {
    Ok(sqlx::query_scalar(
        "UPDATE ai_turns SET answer = '', status = 'pending', \
         meta_json = json_object('requestId', ?) \
         WHERE id = ? AND library_id = ? RETURNING ask_json",
    )
    .bind(request_id)
    .bind(id)
    .bind(library_id)
    .fetch_optional(pool)
    .await?)
}

/// 结束这一轮：只有它仍由 `request_id` 回答时才写入。清空或重试之后，
/// 旧请求迟到的结束只会命中 0 行。
pub async fn finish(
    pool: &SqlitePool,
    id: i64,
    request_id: &str,
    answer: &str,
    status: &str,
    meta_json: Option<&str>,
) -> Result<()> {
    sqlx::query(
        "UPDATE ai_turns SET answer = ?, status = ?, meta_json = ? \
         WHERE id = ? AND json_extract(meta_json, '$.requestId') = ?",
    )
    .bind(answer)
    .bind(status)
    .bind(meta_json)
    .bind(id)
    .bind(request_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// 作为历史的轮次：本书 `id` 之前、已完成且未压缩的，从新到旧，最多 `limit` 条。
pub async fn history(
    pool: &SqlitePool,
    library_id: &str,
    before: i64,
    limit: i64,
) -> Result<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "SELECT ask_json, answer FROM ai_turns \
         WHERE library_id = ? AND id < ? AND status = 'done' AND compressed = 0 \
         ORDER BY id DESC LIMIT ?",
    )
    .bind(library_id)
    .bind(before)
    .bind(limit)
    .fetch_all(pool)
    .await?)
}

/// 本书的整个会话，从旧到新。
pub async fn list(pool: &SqlitePool, library_id: &str) -> Result<Vec<TurnRow>> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, chapter_id, ask_json, answer, status, meta_json, compressed, created_at \
         FROM ai_turns WHERE library_id = ? ORDER BY id",
    )
    .bind(library_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(from_row).collect())
}

/// 恢复备份：在新书里按给定内容插入一行（`row.id` 不用，由新书重新编号）。
pub async fn insert_restored(
    conn: &mut SqliteConnection,
    library_id: &str,
    row: &TurnRow,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO ai_turns \
         (library_id, chapter_id, ask_json, answer, status, meta_json, compressed, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(library_id)
    .bind(&row.chapter_id)
    .bind(&row.ask_json)
    .bind(&row.answer)
    .bind(&row.status)
    .bind(&row.meta_json)
    .bind(row.compressed)
    .bind(&row.created_at)
    .execute(conn)
    .await?;
    Ok(())
}

/// 清空本书的会话（记忆另有自己的清空入口）。
pub async fn clear(pool: &SqlitePool, library_id: &str) -> Result<()> {
    sqlx::query("DELETE FROM ai_turns WHERE library_id = ?")
        .bind(library_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// 启动时：上次退出时还在回答的轮次不会再有结果，标记为出错，留给读者重试。
pub async fn interrupt_pending(pool: &SqlitePool) -> Result<()> {
    sqlx::query(
        "UPDATE ai_turns SET status = 'error', \
         meta_json = json_object('error', '应用关闭时回答还没有完成') WHERE status = 'pending'",
    )
    .execute(pool)
    .await?;
    Ok(())
}
