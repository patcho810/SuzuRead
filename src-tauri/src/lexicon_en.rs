use crate::{
    error::{AppError, Result},
    lexicon::{DictionaryGloss, DictionaryLookupEntry, DictionarySense},
};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    Row, SqlitePool,
};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

pub struct EnglishLexicon {
    pool: SqlitePool,
}
impl EnglishLexicon {
    pub async fn close(self) {
        self.pool.close().await;
    }
    pub async fn open(dir: &Path) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(2)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(dir.join("ecdict.sqlite3"))
                    .read_only(true)
                    .immutable(true),
            )
            .await?;
        let check: String = sqlx::query_scalar("PRAGMA quick_check")
            .fetch_one(&pool)
            .await?;
        let version: String =
            sqlx::query_scalar("SELECT value FROM meta WHERE key='schema_version'")
                .fetch_one(&pool)
                .await?;
        if check != "ok" || version != "1" {
            return Err(AppError::Other("英语词典校验失败".into()));
        }
        // Verify all columns queried at runtime even on a database whose meta looks valid.
        sqlx::query("SELECT e.id,e.word,e.phonetic,e.definition,e.translation,e.pos,e.exchange,f.form FROM entries e LEFT JOIN forms f ON f.entry_id=e.id LIMIT 1").fetch_optional(&pool).await?;
        Ok(Self { pool })
    }
    pub async fn lookup(
        &self,
        preferred: &str,
        surface: &str,
        lemma: Option<&str>,
    ) -> Result<Vec<DictionaryLookupEntry>> {
        let word = normalize(surface);
        let lemma = lemma.map(normalize).unwrap_or_else(|| word.clone());
        let rows=sqlx::query("SELECT DISTINCT e.id,e.word,e.phonetic,e.definition,e.translation,e.pos,e.normalized, CASE WHEN e.normalized=? THEN 0 WHEN e.normalized=? THEN 1 ELSE 2 END AS rank FROM entries e WHERE e.normalized IN (?,?) OR e.id IN (SELECT entry_id FROM forms WHERE form=?) ORDER BY rank,e.id LIMIT 8")
            .bind(&word).bind(&lemma).bind(&word).bind(&lemma).bind(&word).fetch_all(&self.pool).await?;
        let chinese = preferred.to_ascii_lowercase().starts_with("zh");
        rows.into_iter()
            .map(|row| {
                let definition: String = row.try_get("definition")?;
                let translation: String = row.try_get("translation")?;
                let mut glosses = Vec::new();
                for (language, text) in if chinese {
                    [("zh", translation), ("eng", definition)]
                } else {
                    [("eng", definition), ("zh", translation)]
                } {
                    if !text.trim().is_empty() {
                        glosses.push(DictionaryGloss {
                            language: language.into(),
                            text,
                        });
                    }
                }
                let phonetic: String = row.try_get("phonetic")?;
                let pos: String = row.try_get("pos")?;
                Ok(DictionaryLookupEntry {
                    sequence: row.try_get("id")?,
                    headwords: vec![row.try_get("word")?],
                    readings: if phonetic.is_empty() {
                        vec![]
                    } else {
                        vec![phonetic]
                    },
                    common: false,
                    match_kind: if row.try_get::<String, _>("normalized")? == word {
                        "surface".into()
                    } else {
                        "lemma".into()
                    },
                    senses: vec![DictionarySense {
                        pos: if pos.is_empty() { vec![] } else { vec![pos] },
                        glosses,
                    }],
                })
            })
            .collect()
    }
}
fn normalize(value: &str) -> String {
    value
        .trim()
        .nfkc()
        .collect::<String>()
        .replace('’', "'")
        .to_lowercase()
}

#[cfg(test)]
pub(crate) mod tests;
