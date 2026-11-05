use crate::books::BookRecord;
use crate::error::{AppError, Result};
use crate::state::AppState;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tokio::io::AsyncReadExt;

#[tauri::command]
pub async fn backup_book(
    app: AppHandle,
    state: State<'_, AppState>,
    book_id: String,
) -> Result<bool> {
    let picker = app.clone();
    let destination = tauri::async_runtime::spawn_blocking(move || {
        picker
            .dialog()
            .file()
            .add_filter("SuzuRead 作品备份", &["srbackup"])
            .set_file_name("作品备份.srbackup")
            .blocking_save_file()
    })
    .await
    .map_err(|error| AppError::Other(error.to_string()))?;
    let Some(destination) = destination else {
        return Ok(false);
    };
    let path = destination
        .into_path()
        .map_err(|error| AppError::Other(error.to_string()))?;
    let bytes = state.books.backup(&book_id).await?;
    super::project::atomic_write(&path, &bytes).await?;
    Ok(true)
}

#[tauri::command]
pub async fn restore_book_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<BookRecord>> {
    let source = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("SuzuRead 作品备份", &["srbackup"])
            .blocking_pick_file()
    })
    .await
    .map_err(|error| AppError::Other(error.to_string()))?;
    let Some(source) = source else {
        return Ok(None);
    };
    let path = source
        .into_path()
        .map_err(|error| AppError::Other(error.to_string()))?;
    let mut bytes = Vec::new();
    tokio::fs::File::open(path)
        .await?
        .take(256 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .await?;
    state.books.restore_backup(bytes).await.map(Some)
}
