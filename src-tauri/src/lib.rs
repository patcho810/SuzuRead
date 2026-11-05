//! SuzuRead 应用入口。
//!
//! 启动时解析 app_data_dir → 初始化 SQLite 连接池并跑迁移 → 注入 AppState。
//! AI 已接入 OpenAI-compatible 配置、系统 keyring、连接测试与流式对话（Channel）。

mod ai;
mod asset;
mod books;
mod commands;
mod db;
mod dictionary;
mod editor;
mod error;
mod lexicon;
mod lexicon_en;
mod state;

use tauri::Manager;

use crate::state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // 包内图片经自定义协议按需读取（srpkg://localhost/<library_id>/<entry>）。
        // 走 SafeZipReader 取字节，前端 <img> 直接引用，不落地临时文件、不暴露路径。
        .register_asynchronous_uri_scheme_protocol(asset::SCHEME, asset::handle_srpkg_request)
        .setup(|app| {
            // DB 落到 OS 标准位置（Windows: %APPDATA%\<identifier>\）。
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data dir");
            let db_path = app_data_dir.join("suzuread.db");

            // setup 是同步的；用当前 tokio runtime 阻塞跑完初始化。
            let pool = tauri::async_runtime::block_on(db::init_pool(&db_path))
                .expect("failed to initialize database");

            app.manage(
                AppState::new(pool, &app_data_dir)
                    .expect("failed to initialize dictionary manager"),
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::health_check,
            commands::books::list_books,
            commands::books::get_book,
            commands::books::book_for_project,
            commands::books::prepare_book_import,
            commands::books::commit_book_import,
            commands::books::cancel_book_import,
            commands::books::set_book_word_mode,
            commands::readings::get_book_readings,
            commands::readings::save_book_term,
            commands::readings::delete_book_term,
            commands::readings::save_reading_correction,
            commands::readings::delete_reading_correction,
            commands::history::record_query_history,
            commands::history::list_query_history,
            commands::history::delete_query_history,
            commands::ai::get_ai_settings,
            commands::ai::save_ai_settings,
            commands::ai::test_ai_connection,
            commands::ai::stream_ai_chat,
            commands::ai::cancel_ai_chat,
            commands::ai::stream_ai_workflow,
            commands::workflows::load_ai_workflow,
            commands::workflows::save_ai_workflow,
            commands::dictionary::list_dictionary_resources,
            commands::dictionary::get_language_capabilities,
            commands::dictionary::install_local_dictionary,
            commands::dictionary::refresh_dictionary_catalog,
            commands::dictionary::install_dictionary,
            commands::dictionary::cancel_dictionary_install,
            commands::dictionary::remove_dictionary,
            commands::dictionary::tokenize_text,
            commands::dictionary::tokenize_texts,
            commands::dictionary::lookup_word,
            commands::package::import_package,
            commands::package::list_packages,
            commands::package::open_package,
            commands::package::load_chapter,
            commands::package::delete_package,
            commands::progress::save_reading_progress,
            commands::progress::get_reading_progress,
            commands::project::create_project_from_txt,
            commands::project::list_projects,
            commands::project::load_project,
            commands::project::load_project_chapter,
            commands::project::save_project_chapter,
            commands::project::save_editor_state,
            commands::project::update_project_meta,
            commands::project::delete_project,
            commands::project::export_project,
            commands::text_export::export_book_text,
            commands::backup::backup_book,
            commands::backup::restore_book_backup,
            commands::glossaries::glossary_workspace,
            commands::glossaries::save_glossary_collection,
            commands::glossaries::link_book_glossaries,
            commands::glossaries::delete_glossary_collection,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
