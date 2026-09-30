//! 应用共享状态。
//!
//! 持有 SQLite、AI HTTP 客户端与运行时词典管理器。

use sqlx::SqlitePool;

use crate::{ai::AiService, dictionary::DictionaryManager, error::Result};

pub struct AppState {
    pub books: crate::books::BookStore,
    pub pool: SqlitePool,
    pub ai: AiService,
    pub dictionaries: DictionaryManager,
}

impl AppState {
    pub fn new(pool: SqlitePool, app_data_dir: &std::path::Path) -> Result<Self> {
        let ai = AiService::new()?;
        let dictionaries = DictionaryManager::new(app_data_dir, pool.clone())?;
        Ok(Self {
            books: crate::books::BookStore::new(app_data_dir, pool.clone()),
            pool,
            ai,
            dictionaries,
        })
    }
}
