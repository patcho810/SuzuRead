use serde::Serialize;
use sqlx::{FromRow, SqlitePool};

use crate::error::Result;

#[derive(Debug, Clone, FromRow)]
pub struct InstalledDictionary {
    pub dictionary_id: String,
    pub language: String,
    pub engine: String,
    pub version: String,
    pub dir_path: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledDictionaryPublic {
    pub dictionary_id: String,
    pub language: String,
    pub engine: String,
    pub version: String,
    pub sha256: String,
    pub size_bytes: i64,
    pub installed_at: String,
}

impl From<&InstalledDictionary> for InstalledDictionaryPublic {
    fn from(value: &InstalledDictionary) -> Self {
        Self {
            dictionary_id: value.dictionary_id.clone(),
            language: value.language.clone(),
            engine: value.engine.clone(),
            version: value.version.clone(),
            sha256: value.sha256.clone(),
            size_bytes: value.size_bytes,
            installed_at: value.installed_at.clone(),
        }
    }
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<InstalledDictionary>> {
    Ok(sqlx::query_as::<_, InstalledDictionary>(
        "SELECT dictionary_id, language, engine, version, dir_path, sha256, size_bytes, installed_at \
         FROM installed_dictionaries ORDER BY language, dictionary_id",
    )
    .fetch_all(pool)
    .await?)
}

pub async fn find_by_id(pool: &SqlitePool, id: &str) -> Result<Option<InstalledDictionary>> {
    Ok(sqlx::query_as::<_, InstalledDictionary>(
        "SELECT dictionary_id, language, engine, version, dir_path, sha256, size_bytes, installed_at \
         FROM installed_dictionaries WHERE dictionary_id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

pub async fn find_by_language(
    pool: &SqlitePool,
    language: &str,
) -> Result<Option<InstalledDictionary>> {
    Ok(sqlx::query_as::<_, InstalledDictionary>(
        "SELECT dictionary_id, language, engine, version, dir_path, sha256, size_bytes, installed_at \
         FROM installed_dictionaries WHERE language = ? ORDER BY installed_at DESC LIMIT 1",
    )
    .bind(language)
    .fetch_optional(pool)
    .await?)
}

pub async fn upsert(pool: &SqlitePool, value: &InstalledDictionary) -> Result<()> {
    sqlx::query(
        "INSERT INTO installed_dictionaries \
         (dictionary_id, language, engine, version, dir_path, sha256, size_bytes, installed_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, datetime('now')) \
         ON CONFLICT(dictionary_id) DO UPDATE SET \
         language = excluded.language, engine = excluded.engine, version = excluded.version, \
         dir_path = excluded.dir_path, sha256 = excluded.sha256, size_bytes = excluded.size_bytes, \
         installed_at = datetime('now')",
    )
    .bind(&value.dictionary_id)
    .bind(&value.language)
    .bind(&value.engine)
    .bind(&value.version)
    .bind(&value.dir_path)
    .bind(&value.sha256)
    .bind(value.size_bytes)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM installed_dictionaries WHERE dictionary_id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}
