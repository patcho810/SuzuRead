//! 非敏感应用设置读写。
//!
//! API Key 不进入 SQLite；这里只保存 OpenAI-compatible 的 Base URL、模型和鉴权方式。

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
