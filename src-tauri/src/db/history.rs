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
    pub origin: Option<String>,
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

/// 查词记录里同一个词只保留最新一条（含最新的出处）。
pub async fn insert(pool: &SqlitePool, input: &NewHistory) -> Result<()> {
    validate(input)?;
    let source = &input.source;
    if input.origin == "dictionary" {
        sqlx::query("DELETE FROM history WHERE origin = 'dictionary' AND text = ? AND lang = ?")
            .bind(input.text.trim())
            .bind(&input.lang)
            .execute(pool)
            .await?;
    }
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
    if let Some(origin) = &filter.origin {
        if !matches!(origin.as_str(), "dictionary" | "ai") {
            return Err(AppError::Other("未知的记录来源".into()));
        }
        query.push(" AND origin = ").push_bind(origin);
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

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

    async fn pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .in_memory(true)
                    .foreign_keys(true),
            )
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        pool
    }

    fn input(index: usize) -> NewHistory {
        NewHistory {
            request_id: format!("test-{index}"),
            kind: "sentence".into(),
            origin: "ai".into(),
            text: format!("原文{index}"),
            lang: "ja".into(),
            context: Some("雪国".into()),
            translation: "翻译与解析".into(),
            phonetic: None,
            source: HistorySource {
                library_id: None,
                project_id: None,
                source_title: Some("雪国".into()),
                chapter_id: Some("ch1".into()),
                chapter_title: Some("第一章".into()),
                chapter_file: Some("content/ch1.json".into()),
                block_id: Some("b1".into()),
                sentence_id: Some("s1".into()),
            },
        }
    }

    #[tokio::test]
    async fn dictionary_lookups_keep_only_the_latest_per_word() {
        let pool = pool().await;
        let lookup = |id: usize, word: &str, chapter: &str| {
            let mut entry = input(id);
            entry.kind = "word".into();
            entry.origin = "dictionary".into();
            entry.text = word.into();
            entry.source.chapter_id = Some(chapter.into());
            entry
        };
        insert(&pool, &lookup(1, "雪", "ch1")).await.unwrap();
        insert(&pool, &lookup(2, "国", "ch1")).await.unwrap();
        insert(&pool, &lookup(3, "雪", "ch2")).await.unwrap();
        insert(&pool, &input(4)).await.unwrap();
        let filter = HistoryFilter {
            origin: Some("dictionary".into()),
            ..Default::default()
        };
        let page = list(&pool, &filter).await.unwrap();
        let words: Vec<_> = page.items.iter().map(|item| item.text.as_str()).collect();
        assert_eq!(words, ["雪", "国"]);
        assert_eq!(page.items[0].chapter_id.as_deref(), Some("ch2"));
    }

    #[tokio::test]
    async fn history_survives_reopening_and_duplicate_delivery() {
        let path =
            std::env::temp_dir().join(format!("suzuread-history-{}.db", uuid::Uuid::new_v4()));
        let pool = crate::db::init_pool(&path).await.unwrap();
        insert(&pool, &input(1)).await.unwrap();
        insert(&pool, &input(1)).await.unwrap();
        pool.close().await;
        let reopened = crate::db::init_pool(&path).await.unwrap();
        let page = list(&reopened, &HistoryFilter::default()).await.unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].translation.as_deref(), Some("翻译与解析"));
        assert!(page.items[0].created_at.ends_with('Z'));
        reopened.close().await;
        // Windows 的 SQLite 工作线程可能稍晚才释放句柄；清理不作为持久化断言。
        drop(reopened);
        drop(pool);
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn pagination_is_stable_when_new_rows_arrive() {
        let pool = pool().await;
        for index in 0..35 {
            insert(&pool, &input(index)).await.unwrap();
        }
        let first = list(&pool, &HistoryFilter::default()).await.unwrap();
        assert_eq!(first.items.len(), 30);
        insert(&pool, &input(99)).await.unwrap();
        let next = list(
            &pool,
            &HistoryFilter {
                before_id: first.next_cursor,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(next.items.len(), 5);
        assert!(next.next_cursor.is_none());
        assert!(next
            .items
            .iter()
            .all(|item| !first.items.iter().any(|old| old.id == item.id)));
    }

    #[tokio::test]
    async fn searches_literal_content_and_filters_kind() {
        let pool = pool().await;
        let mut word = input(1);
        word.kind = "word".into();
        word.origin = "dictionary".into();
        word.text = "100%_ ' OR 1=1 --".into();
        insert(&pool, &word).await.unwrap();
        insert(&pool, &input(2)).await.unwrap();
        for term in ["%_", "' OR 1=1 --"] {
            let page = list(
                &pool,
                &HistoryFilter {
                    query: Some(term.into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(page.items.len(), 1);
            assert_eq!(page.items[0].kind, "word");
        }
        let page = list(
            &pool,
            &HistoryFilter {
                query: Some("雪国".into()),
                kind: Some("sentence".into()),
                origin: None,
                before_id: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(page.items.len(), 1);
        delete(&pool, page.items[0].id).await.unwrap();
        assert_eq!(
            list(&pool, &HistoryFilter::default())
                .await
                .unwrap()
                .items
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn deleting_sources_keeps_snapshots_and_removes_navigation_ids() {
        let pool = pool().await;
        sqlx::query("INSERT INTO projects (project_id,title,source_lang,target_lang,dir_path) VALUES ('p1','工程','ja','zh','private')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO packages (library_id,file_path,title,source_lang,target_lang,checksum) VALUES ('b1','private','书籍','ja','zh','abc')").execute(&pool).await.unwrap();
        let mut project = input(1);
        project.source.project_id = Some("p1".into());
        let mut book = input(2);
        book.source.library_id = Some("b1".into());
        insert(&pool, &project).await.unwrap();
        insert(&pool, &book).await.unwrap();
        sqlx::query("DELETE FROM projects")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM packages")
            .execute(&pool)
            .await
            .unwrap();
        let page = list(&pool, &HistoryFilter::default()).await.unwrap();
        assert_eq!(page.items.len(), 2);
        assert!(page.items.iter().all(|row| row.project_id.is_none()
            && row.library_id.is_none()
            && row.source_title.as_deref() == Some("雪国")));
        // 来源恰好在回答完成前被删，也不丢弃回答。
        project.request_id = "deleted-source".into();
        insert(&pool, &project).await.unwrap();
    }

    #[tokio::test]
    async fn rejects_invalid_inputs_before_writing() {
        let pool = pool().await;
        let mut value = input(1);
        value.kind = "arbitrary".into();
        assert!(insert(&pool, &value).await.is_err());
        value.kind = "word".into();
        value.translation = " ".into();
        assert!(insert(&pool, &value).await.is_err());
        value.translation = "ok".into();
        value.text = "x".repeat(20_001);
        assert!(insert(&pool, &value).await.is_err());
        assert!(list(&pool, &HistoryFilter::default())
            .await
            .unwrap()
            .items
            .is_empty());
    }

    #[tokio::test]
    async fn migration_preserves_legacy_history() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(include_str!("../../migrations/20260626000001_init.sql"))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO history (kind,text,lang,translation) VALUES ('word','旧记录','ja','保留')",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        let page = list(&pool, &HistoryFilter::default()).await.unwrap();
        assert_eq!(page.items[0].text, "旧记录");
        assert_eq!(page.items[0].translation.as_deref(), Some("保留"));
    }
}
