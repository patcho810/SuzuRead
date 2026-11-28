use std::{collections::HashMap, path::Path};

use serde::Serialize;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    Row, SqlitePool,
};
use unicode_normalization::UnicodeNormalization;

use crate::error::{AppError, Result};

const SCHEMA_VERSION: &str = "1";
const DATABASE_FILE: &str = "jmdict.sqlite3";
const MAX_ENTRIES: usize = 8;
const MAX_SENSES: i64 = 8;
const MAX_GLOSSES: i64 = 4;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryGloss {
    pub language: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionarySense {
    pub pos: Vec<String>,
    pub glosses: Vec<DictionaryGloss>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryLookupEntry {
    pub sequence: i64,
    pub headwords: Vec<String>,
    pub readings: Vec<String>,
    pub common: bool,
    pub match_kind: String,
    pub senses: Vec<DictionarySense>,
}

#[derive(Clone)]
pub struct JmdictLexicon {
    pool: SqlitePool,
}

impl JmdictLexicon {
    pub async fn open(directory: &Path) -> Result<Self> {
        let path = directory.join(DATABASE_FILE);
        if !tokio::fs::try_exists(&path).await? {
            return Err(AppError::Other(format!("missing `{DATABASE_FILE}`")));
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(false)
            .read_only(true)
            .immutable(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(2)
            .connect_with(options)
            .await?;
        let lexicon = Self { pool };
        lexicon.verify().await?;
        Ok(lexicon)
    }

    async fn verify(&self) -> Result<()> {
        let check: String = sqlx::query_scalar("PRAGMA quick_check")
            .fetch_one(&self.pool)
            .await?;
        if check != "ok" {
            return Err(AppError::Other(format!(
                "JMdict quick_check failed: {check}"
            )));
        }
        let version: Option<String> =
            sqlx::query_scalar("SELECT value FROM meta WHERE key = 'schema_version'")
                .fetch_optional(&self.pool)
                .await?;
        if version.as_deref() != Some(SCHEMA_VERSION) {
            return Err(AppError::Other("unsupported JMdict SQLite schema".into()));
        }
        for table in ["entries", "forms", "senses", "sense_pos", "glosses"] {
            let exists: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?",
            )
            .bind(table)
            .fetch_one(&self.pool)
            .await?;
            if exists != 1 {
                return Err(AppError::Other(format!(
                    "JMdict table `{table}` is missing"
                )));
            }
        }
        Ok(())
    }

    pub async fn lookup(
        &self,
        preferred_language: &str,
        surface: &str,
        lemma: Option<&str>,
        phonetic: Option<&str>,
    ) -> Result<Vec<DictionaryLookupEntry>> {
        let surface = normalize(surface);
        let lemma = lemma.map(normalize).filter(|value| !value.is_empty());
        let phonetic = phonetic.map(normalize).filter(|value| !value.is_empty());
        let mut queries = Vec::<(String, &'static str, i32)>::new();
        if let Some(value) = lemma.filter(|value| value != &surface) {
            queries.push((value, "lemma", 0));
        }
        if !surface.is_empty() {
            queries.push((surface, "surface", 10));
        }
        if queries.is_empty() {
            return Ok(Vec::new());
        }

        let mut ranked = HashMap::<i64, (i32, &'static str, bool)>::new();
        for (query, match_kind, base_rank) in queries {
            let rows = sqlx::query(
                "SELECT DISTINCT e.sequence, e.common, \
                 EXISTS(SELECT 1 FROM forms rf WHERE rf.entry_sequence = e.sequence \
                        AND rf.kind = 'reading' AND rf.text = ?) AS reading_match \
                 FROM entries e JOIN forms f ON f.entry_sequence = e.sequence \
                 WHERE f.text = ? LIMIT 64",
            )
            .bind(phonetic.as_deref().unwrap_or(""))
            .bind(query)
            .fetch_all(&self.pool)
            .await?;
            for row in rows {
                let sequence: i64 = row.try_get("sequence")?;
                let common: bool = row.try_get::<i64, _>("common")? != 0;
                let reading_match: bool = row.try_get::<i64, _>("reading_match")? != 0;
                let rank = base_rank - i32::from(reading_match) * 3 - i32::from(common);
                ranked
                    .entry(sequence)
                    .and_modify(|current| {
                        if rank < current.0 {
                            *current = (rank, match_kind, common);
                        }
                    })
                    .or_insert((rank, match_kind, common));
            }
        }

        if ranked.is_empty() {
            if let Some(reading) = phonetic.as_deref() {
                let rows = sqlx::query(
                    "SELECT DISTINCT e.sequence, e.common FROM entries e \
                     JOIN forms f ON f.entry_sequence = e.sequence \
                     WHERE f.kind = 'reading' AND f.text = ? LIMIT 64",
                )
                .bind(reading)
                .fetch_all(&self.pool)
                .await?;
                for row in rows {
                    let sequence: i64 = row.try_get("sequence")?;
                    let common = row.try_get::<i64, _>("common")? != 0;
                    ranked.insert(sequence, (20 - i32::from(common), "reading", common));
                }
            }
        }

        let mut ranked = ranked.into_iter().collect::<Vec<_>>();
        ranked.sort_by_key(|(sequence, (rank, _, _))| (*rank, *sequence));
        ranked.truncate(MAX_ENTRIES);

        let preferred = jmdict_language(preferred_language);
        let mut output = Vec::with_capacity(ranked.len());
        for (sequence, (_, match_kind, common)) in ranked {
            output.push(
                self.load_entry(sequence, common, match_kind, preferred)
                    .await?,
            );
        }
        Ok(output)
    }

    async fn load_entry(
        &self,
        sequence: i64,
        common: bool,
        match_kind: &str,
        preferred: &str,
    ) -> Result<DictionaryLookupEntry> {
        let forms = sqlx::query(
            "SELECT text, kind FROM forms WHERE entry_sequence = ? \
             ORDER BY common DESC, ordinal ASC",
        )
        .bind(sequence)
        .fetch_all(&self.pool)
        .await?;
        let mut headwords = Vec::new();
        let mut readings = Vec::new();
        for row in forms {
            let text: String = row.try_get("text")?;
            let kind: String = row.try_get("kind")?;
            if kind == "reading" {
                readings.push(text);
            } else {
                headwords.push(text);
            }
        }
        if headwords.is_empty() {
            headwords.clone_from(&readings);
        }

        let sense_rows =
            sqlx::query("SELECT id FROM senses WHERE entry_sequence = ? ORDER BY ordinal LIMIT ?")
                .bind(sequence)
                .bind(MAX_SENSES)
                .fetch_all(&self.pool)
                .await?;
        let mut senses = Vec::with_capacity(sense_rows.len());
        for row in sense_rows {
            let sense_id: i64 = row.try_get("id")?;
            let pos = sqlx::query_scalar::<_, String>(
                "SELECT value FROM sense_pos WHERE sense_id = ? ORDER BY ordinal",
            )
            .bind(sense_id)
            .fetch_all(&self.pool)
            .await?;
            let mut gloss_rows = sqlx::query(
                "SELECT language, text FROM glosses WHERE sense_id = ? AND language = ? \
                 ORDER BY ordinal LIMIT ?",
            )
            .bind(sense_id)
            .bind(preferred)
            .bind(MAX_GLOSSES)
            .fetch_all(&self.pool)
            .await?;
            if gloss_rows.is_empty() && preferred != "eng" {
                gloss_rows = sqlx::query(
                    "SELECT language, text FROM glosses WHERE sense_id = ? AND language = 'eng' \
                     ORDER BY ordinal LIMIT ?",
                )
                .bind(sense_id)
                .bind(MAX_GLOSSES)
                .fetch_all(&self.pool)
                .await?;
            }
            let glosses = gloss_rows
                .into_iter()
                .map(|row| {
                    Ok(DictionaryGloss {
                        language: row.try_get("language")?,
                        text: row.try_get("text")?,
                    })
                })
                .collect::<std::result::Result<Vec<_>, sqlx::Error>>()?;
            if !glosses.is_empty() {
                senses.push(DictionarySense { pos, glosses });
            }
        }
        Ok(DictionaryLookupEntry {
            sequence,
            headwords,
            readings,
            common,
            match_kind: match_kind.to_string(),
            senses,
        })
    }
}

fn normalize(value: &str) -> String {
    value.trim().nfkc().collect()
}

fn jmdict_language(value: &str) -> &'static str {
    match value
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "de" => "ger",
        "es" => "spa",
        "fr" => "fre",
        "hu" => "hun",
        "nl" => "dut",
        "ru" => "rus",
        "sl" => "slv",
        "sv" => "swe",
        _ => "eng",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqliteConnectOptions;
    use uuid::Uuid;

    async fn fixture() -> (std::path::PathBuf, JmdictLexicon) {
        let root = std::env::temp_dir().join(format!("suzuread-jmdict-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join(DATABASE_FILE);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                SqliteConnectOptions::new()
                    .filename(&path)
                    .create_if_missing(true),
            )
            .await
            .unwrap();
        sqlx::raw_sql(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL); \
             CREATE TABLE entries (sequence INTEGER PRIMARY KEY, common INTEGER NOT NULL); \
             CREATE TABLE forms (entry_sequence INTEGER, text TEXT, kind TEXT, common INTEGER, ordinal INTEGER); \
             CREATE TABLE senses (id INTEGER PRIMARY KEY, entry_sequence INTEGER, ordinal INTEGER); \
             CREATE TABLE sense_pos (sense_id INTEGER, value TEXT, ordinal INTEGER); \
             CREATE TABLE glosses (sense_id INTEGER, language TEXT, text TEXT, ordinal INTEGER);",
        )
        .execute(&pool)
        .await
        .unwrap();
        for statement in [
            "INSERT INTO meta VALUES ('schema_version', '1')",
            "INSERT INTO entries VALUES (1001, 1), (1002, 0)",
            "INSERT INTO forms VALUES (1001, '日本語', 'headword', 1, 0), (1001, 'にほんご', 'reading', 1, 1), (1002, '日本', 'headword', 0, 0), (1002, 'にほん', 'reading', 0, 1)",
            "INSERT INTO senses VALUES (1, 1001, 0), (2, 1002, 0)",
            "INSERT INTO sense_pos VALUES (1, 'n', 0), (2, 'n-pr', 0)",
            "INSERT INTO glosses VALUES (1, 'eng', 'Japanese language', 0), (1, 'ger', 'japanische Sprache', 0), (2, 'eng', 'Japan', 0)",
        ] {
            sqlx::query(statement).execute(&pool).await.unwrap();
        }
        pool.close().await;
        let lexicon = JmdictLexicon::open(&root).await.unwrap();
        (root, lexicon)
    }

    #[tokio::test]
    async fn lookup_prefers_lemma_and_reading_match() {
        let (root, lexicon) = fixture().await;
        let entries = lexicon
            .lookup("en", "日本", Some("日本語"), Some("にほんご"))
            .await
            .unwrap();
        assert_eq!(entries[0].sequence, 1001);
        assert_eq!(entries[0].match_kind, "lemma");
        assert_eq!(entries[0].senses[0].glosses[0].text, "Japanese language");
        lexicon.pool.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn lookup_uses_supported_language_and_falls_back_to_english() {
        let (root, lexicon) = fixture().await;
        let german = lexicon
            .lookup("de-DE", "日本語", None, Some("にほんご"))
            .await
            .unwrap();
        assert_eq!(german[0].senses[0].glosses[0].language, "ger");
        let chinese = lexicon
            .lookup("zh-CN", "日本語", None, Some("にほんご"))
            .await
            .unwrap();
        assert_eq!(chinese[0].senses[0].glosses[0].language, "eng");
        lexicon.pool.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[ignore = "requires SUZUREAD_JMDICT_DIR pointing at a released JMdict directory"]
    async fn released_jmdict_golden_lookup() {
        let directory = std::env::var("SUZUREAD_JMDICT_DIR")
            .expect("set SUZUREAD_JMDICT_DIR to the extracted release directory");
        let lexicon = JmdictLexicon::open(Path::new(&directory)).await.unwrap();
        let entries = lexicon
            .lookup("zh-CN", "食べた", Some("食べる"), Some("たべる"))
            .await
            .unwrap();
        assert!(!entries.is_empty());
        assert!(entries[0].headwords.iter().any(|value| value == "食べる"));
        assert_eq!(entries[0].match_kind, "lemma");
        assert!(entries[0]
            .senses
            .iter()
            .flat_map(|sense| &sense.glosses)
            .any(|gloss| gloss.language == "eng" && gloss.text.contains("eat")));
        lexicon.pool.close().await;
    }
}
