//! 旧版「本书词表」与「读音修订」的数据。新界面不再写入，只供备份恢复与启动迁移读取。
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

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookReadings {
    pub terms: Vec<BookTerm>,
    pub corrections: Vec<ReadingCorrection>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_normalize_kana_and_reject_non_readings() {
        assert_eq!(normalize_reading(" キョウ ").unwrap(), "きょう");
        assert_eq!(normalize_reading("ｶﾞｯｺｳ").unwrap(), "がっこう");
        assert_eq!(normalize_reading("コーヒー").unwrap(), "こーひー");
        for value in ["", "今日", "abc", "きょ\nう", "<script>"] {
            assert!(normalize_reading(value).is_err());
        }
    }
}
