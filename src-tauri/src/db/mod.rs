//! SQLite 连接池初始化 + 迁移。
//!
//! 核心逻辑全在 Rust；前端只通过 invoke 调用命令，不直接执行 SQL。
//! 迁移文件在 `src-tauri/migrations/`，启动时由 `sqlx::migrate!` 执行。

pub mod dictionaries;
pub mod glossaries;
pub mod history;
pub mod packages;
pub mod progress;
pub mod projects;
pub mod readings;
pub mod settings;

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;

use crate::error::Result;

/// 打开（必要时创建）指定路径的 SQLite 库并跑完迁移。
pub async fn init_pool(db_path: &Path) -> Result<SqlitePool> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        // WAL：桌面单进程多连接下读写并发更顺，掉电更安全。
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    Ok(pool)
}
