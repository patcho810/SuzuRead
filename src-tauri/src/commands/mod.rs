//! Tauri 命令层 —— 前端唯一的后端入口。
//!
//! 健康检查、AI 设置、包 / 工程 / 进度与词典操作均从这里注册。
//! history 命令在后续周次接入。

pub mod ai;
pub mod dictionary;
pub mod package;
pub mod progress;
pub mod project;

use serde::Serialize;

use crate::error::Result;
use crate::state::AppState;

#[derive(Serialize)]
pub struct HealthReport {
    /// SQLite 已执行到的最新迁移版本号。
    pub migration_version: Option<i64>,
    pub ok: bool,
}

/// 探活：确认连接池可用并读到已应用的迁移版本。
#[tauri::command]
pub async fn health_check(state: tauri::State<'_, AppState>) -> Result<HealthReport> {
    let version: Option<i64> = sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations")
        .fetch_one(&state.pool)
        .await?;

    Ok(HealthReport {
        migration_version: version,
        ok: true,
    })
}
