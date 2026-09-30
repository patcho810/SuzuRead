//! 书籍词表与当前位置读音修订。不改变原始书包，所有操作按 library_id 隔离。
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use unicode_normalization::UnicodeNormalization;

use crate::error::{AppError, Result};

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct BookTerm {
    pub id: i64,
    pub term: String,
    pub reading: Option<String>,
    pub gloss: String,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookTermInput {
    pub id: Option<i64>,
    pub term: String,
    pub reading: Option<String>,
    pub gloss: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ReadingCorrection {
    pub id: i64,
    pub chapter_id: String,
    pub sentence_id: String,
    pub s: i64,
    pub e: i64,
    pub surface: String,
    pub reading: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorrectionInput {
    pub chapter_file: String,
    pub chapter_id: String,
    pub sentence_id: String,
    pub s: u32,
    pub e: u32,
    pub surface: String,
    pub reading: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookReadings {
    pub terms: Vec<BookTerm>,
    pub corrections: Vec<ReadingCorrection>,
}

fn bounded(value: &str, limit: usize) -> Result<()> {
    if value.chars().count() > limit || value.chars().any(|c| c.is_control() && c != '\n') {
        return Err(AppError::Other("词条内容过长或包含无效字符".into()));
    }
    Ok(())
}

pub fn normalize_reading(value: &str) -> Result<String> {
    let normalized: String = value
        .trim()
        .nfkc()
        .map(|c| {
            if ('ァ'..='ヶ').contains(&c) {
                char::from_u32(c as u32 - 0x60).unwrap_or(c)
            } else {
                c
            }
        })
        .collect();
    if normalized.is_empty()
        || normalized.chars().count() > 200
        || !normalized
            .chars()
            .all(|c| ('ぁ'..='ゖ').contains(&c) || matches!(c, 'ゝ' | 'ゞ' | 'ー' | '・'))
    {
        return Err(AppError::Other(
            "读音请填写假名（最多 200 字，可含长音符号）".into(),
        ));
    }
    Ok(normalized)
}

pub async fn ensure_book(pool: &SqlitePool, library_id: &str) -> Result<()> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM packages WHERE library_id = ?)")
            .bind(library_id)
            .fetch_one(pool)
            .await?;
    if !exists {
        return Err(AppError::Other("书籍已不存在，请返回书架重新打开".into()));
    }
    Ok(())
}

pub async fn get(pool: &SqlitePool, library_id: &str) -> Result<BookReadings> {
    ensure_book(pool, library_id).await?;
    let terms = sqlx::query_as("SELECT id, term, reading, gloss, note FROM book_terms WHERE library_id = ? ORDER BY id DESC")
        .bind(library_id).fetch_all(pool).await?;
    let corrections = sqlx::query_as("SELECT id, chapter_id, sentence_id, start_utf16 AS s, end_utf16 AS e, surface, reading FROM reading_corrections WHERE library_id = ? ORDER BY id DESC")
        .bind(library_id).fetch_all(pool).await?;
    Ok(BookReadings { terms, corrections })
}

pub async fn save_term(pool: &SqlitePool, library_id: &str, input: BookTermInput) -> Result<()> {
    ensure_book(pool, library_id).await?;
    let term = input.term.trim();
    bounded(term, 200)?;
    bounded(&input.gloss, 2000)?;
    bounded(input.note.as_deref().unwrap_or_default(), 2000)?;
    if term.is_empty() {
        return Err(AppError::Other("请填写词语原文".into()));
    }
    let source_lang: String =
        sqlx::query_scalar("SELECT source_lang FROM packages WHERE library_id = ?")
            .bind(library_id)
            .fetch_one(pool)
            .await?;
    let reading = input
        .reading
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|value| {
            if crate::books::primary(&source_lang) == "ja" {
                normalize_reading(value)
            } else {
                bounded(value, 200)?;
                Ok(value.trim().to_string())
            }
        })
        .transpose()?;
    if reading.is_none()
        && input.gloss.trim().is_empty()
        && input.note.as_deref().unwrap_or_default().trim().is_empty()
    {
        return Err(AppError::Other("请至少填写读音、译名或备注中的一项".into()));
    }
    let duplicate: Option<i64> =
        sqlx::query_scalar("SELECT id FROM book_terms WHERE library_id = ? AND term = ?")
            .bind(library_id)
            .bind(term)
            .fetch_optional(pool)
            .await?;
    if duplicate.is_some() && duplicate != input.id {
        return Err(AppError::Other("本书已有同名词条，请编辑已有词条".into()));
    }
    if let Some(id) = input.id {
        let result = sqlx::query("UPDATE book_terms SET term = ?, reading = ?, gloss = ?, note = ? WHERE library_id = ? AND id = ?")
            .bind(term).bind(reading).bind(input.gloss.trim()).bind(input.note).bind(library_id).bind(id).execute(pool).await?;
        if result.rows_affected() == 0 {
            return Err(AppError::Other("词条已不存在，请刷新后重试".into()));
        }
    } else {
        sqlx::query("INSERT INTO book_terms (library_id, term, reading, gloss, note) VALUES (?, ?, ?, ?, ?)")
            .bind(library_id).bind(term).bind(reading).bind(input.gloss.trim()).bind(input.note).execute(pool).await?;
    }
    Ok(())
}

/// command 层先校验书包中的原句；这里再次约束偏移和文本长度。
pub async fn save_correction(
    pool: &SqlitePool,
    library_id: &str,
    input: &CorrectionInput,
) -> Result<()> {
    ensure_book(pool, library_id).await?;
    bounded(&input.surface, 200)?;
    bounded(&input.chapter_id, 2000)?;
    bounded(&input.sentence_id, 2000)?;
    if input.e <= input.s || input.surface.encode_utf16().count() != (input.e - input.s) as usize {
        return Err(AppError::Other("词语位置无效，请重新选择原文".into()));
    }
    let reading = normalize_reading(&input.reading)?;
    // 同一句重叠修订采用本次选择；事务防止删除旧修订后写入失败。
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM reading_corrections WHERE library_id = ? AND chapter_id = ? AND sentence_id = ? AND start_utf16 < ? AND end_utf16 > ?")
        .bind(library_id).bind(&input.chapter_id).bind(&input.sentence_id).bind(input.e).bind(input.s)
        .execute(&mut *transaction).await?;
    sqlx::query("INSERT INTO reading_corrections (library_id, chapter_id, sentence_id, start_utf16, end_utf16, surface, reading) VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT(library_id, chapter_id, sentence_id, start_utf16, end_utf16) DO UPDATE SET surface=excluded.surface, reading=excluded.reading")
        .bind(library_id).bind(&input.chapter_id).bind(&input.sentence_id).bind(input.s).bind(input.e)
        .bind(&input.surface).bind(reading).execute(&mut *transaction).await?;
    transaction.commit().await?;
    Ok(())
}

pub async fn delete_term(pool: &SqlitePool, library_id: &str, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM book_terms WHERE library_id = ? AND id = ?")
        .bind(library_id)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_correction(pool: &SqlitePool, library_id: &str, id: i64) -> Result<()> {
    sqlx::query("DELETE FROM reading_corrections WHERE library_id = ? AND id = ?")
        .bind(library_id)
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
        books(&pool).await;
        pool
    }
    async fn books(pool: &SqlitePool) {
        for id in ["book1", "book2"] {
            sqlx::query("INSERT INTO packages (library_id,file_path,title,source_lang,target_lang,checksum) VALUES (?, 'private', '书名', 'ja', 'zh', ?)")
                .bind(id).bind(id).execute(pool).await.unwrap();
        }
    }
    fn term() -> BookTermInput {
        BookTermInput {
            id: None,
            term: "今日".into(),
            reading: Some("キョウ".into()),
            gloss: "今天".into(),
            note: Some("本书读法".into()),
        }
    }
    fn correction() -> CorrectionInput {
        CorrectionInput {
            chapter_file: "content/ch1.json".into(),
            chapter_id: "c1".into(),
            sentence_id: "s1".into(),
            s: 0,
            e: 2,
            surface: "今日".into(),
            reading: "コンニチ".into(),
        }
    }

    #[test]
    fn readings_normalize_kana_and_reject_non_readings() {
        assert_eq!(normalize_reading(" キョウ ").unwrap(), "きょう");
        assert_eq!(normalize_reading("ｶﾞｯｺｳ").unwrap(), "がっこう");
        assert_eq!(normalize_reading("コーヒー").unwrap(), "こーひー");
        for value in ["", "今日", "abc", "きょ\nう", "<script>"] {
            assert!(normalize_reading(value).is_err());
        }
    }

    #[tokio::test]
    async fn term_crud_is_isolated_by_book() {
        let pool = pool().await;
        save_term(&pool, "book1", term()).await.unwrap();
        let state = get(&pool, "book1").await.unwrap();
        let id = state.terms[0].id;
        assert_eq!(state.terms[0].reading.as_deref(), Some("きょう"));
        assert!(get(&pool, "book2").await.unwrap().terms.is_empty());
        assert!(save_term(&pool, "book1", term()).await.is_err());
        let mut edit = term();
        edit.id = Some(id);
        edit.gloss = "今日（修订）".into();
        assert!(save_term(&pool, "book2", edit).await.is_err());
        delete_term(&pool, "book2", id).await.unwrap();
        assert_eq!(get(&pool, "book1").await.unwrap().terms.len(), 1);
        let mut edit = term();
        edit.id = Some(id);
        edit.reading = None;
        save_term(&pool, "book1", edit).await.unwrap();
        assert!(get(&pool, "book1").await.unwrap().terms[0]
            .reading
            .is_none());
        delete_term(&pool, "book1", id).await.unwrap();
        assert!(get(&pool, "book1").await.unwrap().terms.is_empty());
    }

    #[tokio::test]
    async fn corrections_replace_only_overlapping_occurrences() {
        let pool = pool().await;
        save_correction(&pool, "book1", &correction())
            .await
            .unwrap();
        let mut next = correction();
        next.s = 3;
        next.e = 5;
        save_correction(&pool, "book1", &next).await.unwrap();
        let mut replacement = correction();
        replacement.reading = "きょう".into();
        save_correction(&pool, "book1", &replacement).await.unwrap();
        let state = get(&pool, "book1").await.unwrap();
        assert_eq!(state.corrections.len(), 2);
        assert_eq!(state.corrections[0].reading, "きょう");
        delete_correction(&pool, "book2", state.corrections[0].id)
            .await
            .unwrap();
        assert_eq!(get(&pool, "book1").await.unwrap().corrections.len(), 2);
        delete_correction(&pool, "book1", state.corrections[0].id)
            .await
            .unwrap();
        assert_eq!(get(&pool, "book1").await.unwrap().corrections.len(), 1);
        // 部分重叠也替换旧规则，相邻但不重叠的范围仍保留。
        replacement.s = 2;
        replacement.e = 4;
        save_correction(&pool, "book1", &replacement).await.unwrap();
        let state = get(&pool, "book1").await.unwrap();
        assert_eq!(state.corrections.len(), 1);
        assert_eq!(state.corrections[0].s, 2);
        replacement.s = 4;
        replacement.e = 6;
        save_correction(&pool, "book1", &replacement).await.unwrap();
        assert_eq!(get(&pool, "book1").await.unwrap().corrections.len(), 2);
    }

    #[tokio::test]
    async fn deleting_a_book_cascades_without_touching_other_books() {
        let pool = pool().await;
        for id in ["book1", "book2"] {
            save_term(&pool, id, term()).await.unwrap();
            save_correction(&pool, id, &correction()).await.unwrap();
        }
        sqlx::query("DELETE FROM packages WHERE library_id = 'book1'")
            .execute(&pool)
            .await
            .unwrap();
        assert!(get(&pool, "book1").await.is_err());
        assert_eq!(get(&pool, "book2").await.unwrap().terms.len(), 1);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM reading_corrections")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn persisted_terms_and_corrections_survive_reopening() {
        let path =
            std::env::temp_dir().join(format!("suzuread-readings-{}.db", uuid::Uuid::new_v4()));
        let pool = crate::db::init_pool(&path).await.unwrap();
        books(&pool).await;
        save_term(&pool, "book1", term()).await.unwrap();
        save_correction(&pool, "book1", &correction())
            .await
            .unwrap();
        pool.close().await;
        drop(pool);
        let reopened = crate::db::init_pool(&path).await.unwrap();
        let data = get(&reopened, "book1").await.unwrap();
        assert_eq!(data.terms[0].term, "今日");
        assert_eq!(data.corrections[0].reading, "こんにち");
        reopened.close().await;
        drop(reopened);
        let _ = std::fs::remove_file(path);
    }
}
