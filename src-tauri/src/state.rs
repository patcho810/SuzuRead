//! 应用共享状态。
//!
//! W1: 仅持有 SQLite 连接池。AI 注册中心 / 语言注册中心在 W4 / 后续接入。

use sqlx::SqlitePool;

use crate::{dictionary::DictionaryManager, error::Result};

pub struct AppState {
    pub pool: SqlitePool,
    pub dictionaries: DictionaryManager,
}

impl AppState {
    pub fn new(pool: SqlitePool, app_data_dir: &std::path::Path) -> Result<Self> {
        let dictionaries = DictionaryManager::new(app_data_dir, pool.clone())?;
        Ok(Self { pool, dictionaries })
    }
}
