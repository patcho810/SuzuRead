//! SuzuRead 应用入口。
//!
//! W1: 启动时解析 app_data_dir → 初始化 SQLite 连接池并跑迁移 → 注入 AppState。
//! 命令 / AI / 语言注册中心在后续周次接入。

mod commands;
mod db;
mod error;
mod state;

use tauri::Manager;

use crate::state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // DB 落到 OS 标准位置（Windows: %APPDATA%\<identifier>\）。
            let db_path = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data dir")
                .join("suzuread.db");

            // setup 是同步的；用当前 tokio runtime 阻塞跑完初始化。
            let pool = tauri::async_runtime::block_on(db::init_pool(&db_path))
                .expect("failed to initialize database");

            app.manage(AppState::new(pool));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::health_check,
            commands::package::import_package,
            commands::package::list_packages,
            commands::package::open_package,
            commands::package::load_chapter,
            commands::package::delete_package,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
