//! AI 服务列表与用途分配。API Key 不进 SQLite。

use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, SqlitePool};

use crate::{db::settings::StoredAiSettings, error::Result};

/// 旧版单一配置迁移成的服务 id；它沿用旧的 keyring 账户。
pub const DEFAULT_SERVICE_ID: &str = "default";
const ROLES_KEY: &str = "ai.roles";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAiService {
    pub id: String,
    pub name: String,
    pub connection: StoredAiSettings,
    /// 每次请求最多发送的输入字数。
    pub context_chars: u32,
}

/// 用途 → 服务 id。缺省或指向已删除的服务时用列表里第一个。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiRoles {
    pub chat: Option<String>,
    pub translate: Option<String>,
    pub organize: Option<String>,
}

type Row = (String, String, String, String, bool, u32);

fn from_row((id, name, base_url, model, no_auth, context_chars): Row) -> StoredAiService {
    StoredAiService {
        id,
        name,
        connection: StoredAiSettings {
            base_url,
            model,
            no_auth,
        },
        context_chars,
    }
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<StoredAiService>> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, name, base_url, model, no_auth, context_chars FROM ai_services \
         ORDER BY position, id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(from_row).collect())
}

/// Inserts at the end of the list, or updates in place keeping its position.
pub async fn upsert<'e>(
    executor: impl sqlx::Executor<'e, Database = Sqlite>,
    service: &StoredAiService,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO ai_services (id, name, base_url, model, no_auth, context_chars, position) \
         VALUES (?, ?, ?, ?, ?, ?, (SELECT COALESCE(MAX(position), -1) + 1 FROM ai_services)) \
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, base_url = excluded.base_url, \
         model = excluded.model, no_auth = excluded.no_auth, \
         context_chars = excluded.context_chars",
    )
    .bind(&service.id)
    .bind(&service.name)
    .bind(&service.connection.base_url)
    .bind(&service.connection.model)
    .bind(service.connection.no_auth)
    .bind(service.context_chars)
    .execute(executor)
    .await?;
    Ok(())
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM ai_services WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn load_roles(pool: &SqlitePool) -> Result<AiRoles> {
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
        .bind(ROLES_KEY)
        .fetch_optional(pool)
        .await?;
    Ok(value
        .map(|raw| serde_json::from_str(&raw))
        .transpose()?
        .unwrap_or_default())
}

pub async fn save_roles(pool: &SqlitePool, roles: &AiRoles) -> Result<()> {
    sqlx::query(
        "INSERT INTO settings (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(ROLES_KEY)
    .bind(serde_json::to_string(roles)?)
    .execute(pool)
    .await?;
    Ok(())
}

/// 把旧版单一配置搬进服务列表成为 `default` 服务（排在已有服务之后），并删除旧记录。
pub async fn migrate_single_config(pool: &SqlitePool, context_chars: u32) -> Result<()> {
    let Some(old) = crate::db::settings::load_ai_settings(pool).await? else {
        return Ok(());
    };
    let mut tx = pool.begin().await?;
    let migrated: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM ai_services WHERE id = ?)")
            .bind(DEFAULT_SERVICE_ID)
            .fetch_one(&mut *tx)
            .await?;
    if !migrated && !old.base_url.is_empty() && !old.model.is_empty() {
        let service = StoredAiService {
            id: DEFAULT_SERVICE_ID.into(),
            name: old.model.clone(),
            connection: old,
            context_chars,
        };
        upsert(&mut *tx, &service).await?;
    }
    crate::db::settings::delete_ai_settings(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
