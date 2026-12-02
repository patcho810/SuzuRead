//! 连接参数类型，以及旧版单一 AI 配置的读取与删除（现在的服务列表见 `ai_services`）。
//!
//! API Key 不进入 SQLite。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::Result;

const AI_SETTINGS_KEY: &str = "ai.openai_compatible";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAiSettings {
    pub base_url: String,
    pub model: String,
    pub no_auth: bool,
}

pub async fn load_ai_settings(pool: &SqlitePool) -> Result<Option<StoredAiSettings>> {
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
        .bind(AI_SETTINGS_KEY)
        .fetch_optional(pool)
        .await?;

    value
        .map(|raw| serde_json::from_str(&raw))
        .transpose()
        .map_err(Into::into)
}

pub async fn delete_ai_settings<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Sqlite>,
) -> Result<()> {
    sqlx::query("DELETE FROM settings WHERE key = ?")
        .bind(AI_SETTINGS_KEY)
        .execute(executor)
        .await?;
    Ok(())
}

/// Only tests still write the old record, to exercise the migration.
#[cfg(test)]
pub async fn save_ai_settings(pool: &SqlitePool, settings: &StoredAiSettings) -> Result<()> {
    let value = serde_json::to_string(settings)?;
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(AI_SETTINGS_KEY)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use sqlx::sqlite::SqlitePoolOptions;

    use super::*;

    #[tokio::test]
    async fn ai_settings_round_trip_without_secret_material() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("open in-memory sqlite");
        sqlx::query("CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL)")
            .execute(&pool)
            .await
            .expect("create settings table");

        let settings = StoredAiSettings {
            base_url: "https://example.com/v1".into(),
            model: "reader-model".into(),
            no_auth: false,
        };
        save_ai_settings(&pool, &settings)
            .await
            .expect("save settings");

        assert_eq!(load_ai_settings(&pool).await.unwrap(), Some(settings));
        let raw: String = sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
            .bind(AI_SETTINGS_KEY)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(!raw.to_ascii_lowercase().contains("api_key"));
    }
}
