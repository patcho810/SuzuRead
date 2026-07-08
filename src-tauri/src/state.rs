//! 应用共享状态。
//!
//! W1: 仅持有 SQLite 连接池。AI 注册中心 / 语言注册中心在 W4 / 后续接入。

use sqlx::SqlitePool;

pub struct AppState {
    pub pool: SqlitePool,
}

impl AppState {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}
