//! 查询结果归档。来源删除时保留文本快照；所有条件使用绑定参数。
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use crate::error::{AppError, Result};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySource {
    pub library_id: Option<String>,
    pub project_id: Option<String>,
    pub source_title: Option<String>,
    pub chapter_id: Option<String>,
    pub chapter_title: Option<String>,
    pub chapter_file: Option<String>,
    pub block_id: Option<String>,
    pub sentence_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewHistory {
    pub request_id: String,
    pub kind: String,
    pub origin: String,
    pub text: String,
    pub lang: String,
    pub context: Option<String>,
    pub translation: String,
    pub phonetic: Option<String>,
    pub source: HistorySource,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRecord {
    pub id: i64,
    pub kind: String,
    pub origin: String,
    pub text: String,
    pub lang: String,
    pub context: Option<String>,
    pub translation: Option<String>,
    pub phonetic: Option<String>,
    pub library_id: Option<String>,
    pub project_id: Option<String>,
    pub source_title: Option<String>,
    pub chapter_id: Option<String>,
    pub chapter_title: Option<String>,
    pub chapter_file: Option<String>,
    pub block_id: Option<String>,
    pub sentence_id: Option<String>,
    pub created_at: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFilter {
    pub query: Option<String>,
    pub kind: Option<String>,
    pub before_id: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    pub items: Vec<HistoryRecord>,
    pub next_cursor: Option<i64>,
}

const COLUMNS: &str = "id, kind, origin, text, lang, context, translation, phonetic, \
    library_id, project_id, source_title, chapter_id, chapter_title, chapter_file, \
    block_id, sentence_id, strftime('%Y-%m-%dT%H:%M:%SZ', created_at) AS created_at";
const PAGE_SIZE: usize = 30;

fn check_length(value: &str, max: usize) -> Result<()> {
    if value.chars().count() > max || value.contains('\0') {
        return Err(AppError::Other("历史记录内容过长或包含无效字符".into()));
    }
    Ok(())
}

fn validate(input: &NewHistory) -> Result<()> {
    if !matches!(input.kind.as_str(), "word" | "sentence" | "question")
        || !matches!(input.origin.as_str(), "dictionary" | "ai")
        || input.text.trim().is_empty()
        || input.translation.trim().is_empty()
        || input.lang.trim().is_empty()
        || input.request_id.is_empty()
        || !input
            .request_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        || (input.source.library_id.is_some() && input.source.project_id.is_some())
    {
        return Err(AppError::Other("历史记录参数无效".into()));
    }
    check_length(&input.request_id, 64)?;
    check_length(&input.text, 20_000)?;
    check_length(&input.translation, 200_000)?;
    check_length(&input.lang, 64)?;
    check_length(input.context.as_deref().unwrap_or_default(), 20_000)?;
    let source = &input.source;
    for value in [
        &input.phonetic,
        &source.library_id,
        &source.project_id,
        &source.source_title,
        &source.chapter_id,
        &source.chapter_title,
        &source.chapter_file,
        &source.block_id,
        &source.sentence_id,
    ]
    .into_iter()
    .flatten()
    {
        check_length(value, 2_000)?;
    }
    Ok(())
}

/// 同一个请求只写一次；在回答过程中删除了来源，也保留可读的结果快照。
pub async fn insert(pool: &SqlitePool, input: &NewHistory) -> Result<()> {
    validate(input)?;
    let source = &input.source;
    sqlx::query(
        "INSERT INTO history (request_key, kind, origin, text, lang, context, translation, \
         phonetic, library_id, project_id, source_title, chapter_id, chapter_title, \
         chapter_file, block_id, sentence_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?, \
         (SELECT library_id FROM packages WHERE library_id = ?), \
         (SELECT project_id FROM projects WHERE project_id = ?), ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(request_key) DO NOTHING",
    )
    .bind(&input.request_id)
    .bind(&input.kind)
    .bind(&input.origin)
    .bind(input.text.trim())
    .bind(&input.lang)
    .bind(&input.context)
    .bind(&input.translation)
    .bind(&input.phonetic)
    .bind(&source.library_id)
    .bind(&source.project_id)
    .bind(&source.source_title)
    .bind(&source.chapter_id)
    .bind(&source.chapter_title)
    .bind(&source.chapter_file)
    .bind(&source.block_id)
    .bind(&source.sentence_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list(pool: &SqlitePool, filter: &HistoryFilter) -> Result<HistoryPage> {
    let mut query =
        QueryBuilder::<Sqlite>::new(format!("SELECT {COLUMNS} FROM history WHERE 1 = 1"));
    if let Some(kind) = &filter.kind {
        if !matches!(kind.as_str(), "word" | "sentence" | "question") {
            return Err(AppError::Other("未知的历史记录类型".into()));
        }
        query.push(" AND kind = ").push_bind(kind);
    }
    if let Some(before) = filter.before_id {
        query.push(" AND id < ").push_bind(before);
    }
    if let Some(term) = filter
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        check_length(term, 200)?;
        // instr 按字面搜索，%、_、引号都不会变成通配符或 SQL。
        query
            .push(
                " AND instr(lower(text || char(10) || coalesce(context, '') || char(10) || \
            coalesce(translation, '') || char(10) || coalesce(source_title, '')), lower(",
            )
            .push_bind(term)
            .push(")) > 0");
    }
    query
        .push(" ORDER BY id DESC LIMIT ")
        .push_bind((PAGE_SIZE + 1) as i64);
    let mut items = query
        .build_query_as::<HistoryRecord>()
        .fetch_all(pool)
        .await?;
    let has_more = items.len() > PAGE_SIZE;
    items.truncate(PAGE_SIZE);
    let next_cursor = if has_more {
        items.last().map(|item| item.id)
    } else {
        None
    };
    Ok(HistoryPage { items, next_cursor })
}

pub async fn delete(pool: &SqlitePool, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM history WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
