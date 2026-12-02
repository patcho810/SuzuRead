//! SQLite 连接池初始化 + 迁移。
//!
//! 核心逻辑全在 Rust；前端只通过 invoke 调用命令，不直接执行 SQL。
//! 迁移文件在 `src-tauri/migrations/`，启动时由 `sqlx::migrate!` 执行。

pub mod ai_services;
pub mod ai_turns;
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

#[cfg(test)]
mod tests {
    use sqlx::sqlite::SqlitePoolOptions;

    /// 迁移合法性：内存库跑完所有迁移，projects 表可增查（含 20260714000001_projects）。
    #[tokio::test]
    async fn migrations_apply_and_projects_table_works() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("open in-memory sqlite");

        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("migrations run clean");

        // 往 projects 插一行再查回，确认表结构 + 默认值可用。
        sqlx::query(
            "INSERT INTO projects (project_id, title, source_lang, target_lang, dir_path) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind("p1")
        .bind("Demo")
        .bind("ja")
        .bind("zh-CN")
        .bind("/tmp/projects/p1")
        .execute(&pool)
        .await
        .expect("insert project row");

        let (title, authors_json): (String, String) =
            sqlx::query_as("SELECT title, authors_json FROM projects WHERE project_id = ?")
                .bind("p1")
                .fetch_one(&pool)
                .await
                .expect("fetch project row");
        assert_eq!(title, "Demo");
        assert_eq!(authors_json, "[]"); // DEFAULT '[]'

        sqlx::query(
            "INSERT INTO installed_dictionaries \
             (dictionary_id, language, engine, version, dir_path, sha256, size_bytes) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind("ja-ipadic")
        .bind("ja")
        .bind("lindera-ipadic")
        .bind("1")
        .bind("/tmp/dictionaries/ja-ipadic/1")
        .bind("abc")
        .bind(123_i64)
        .execute(&pool)
        .await
        .expect("insert dictionary row");

        let (version, resource_kind): (String, String) = sqlx::query_as(
            "SELECT version, resource_kind FROM installed_dictionaries WHERE dictionary_id = ?",
        )
        .bind("ja-ipadic")
        .fetch_one(&pool)
        .await
        .expect("fetch dictionary row");
        assert_eq!(version, "1");
        assert_eq!(resource_kind, "tokenizer");
    }
}
