use crate::{
    books::{BookRecord, ImportOptions, ImportPreview, ImportedBook, TranslationWrite, WordMode},
    error::{AppError, Result},
    state::AppState,
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tokio::io::AsyncReadExt;

#[tauri::command]
pub async fn list_books(state: State<'_, AppState>) -> Result<Vec<BookRecord>> {
    state.books.list().await
}
#[tauri::command]
pub async fn get_book(state: State<'_, AppState>, book_id: String) -> Result<BookRecord> {
    state.books.open(&book_id).await
}
#[tauri::command]
pub async fn book_for_project(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<BookRecord> {
    let id = state
        .books
        .project_book_id(&project_id)
        .await?
        .ok_or_else(|| AppError::Other("书籍不存在".into()))?;
    state.books.record(&id).await
}
#[tauri::command]
pub async fn prepare_book_import(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportPreview>> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("Books", &["txt", "srpkg"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|e| AppError::Other(e.to_string()))?;
    let filename = path
        .file_name()
        .ok_or_else(|| AppError::Other("无效文件名".into()))?
        .to_string_lossy()
        .into_owned();
    let limit = if filename.to_ascii_lowercase().ends_with(".txt") {
        32 * 1024 * 1024
    } else {
        256 * 1024 * 1024
    };
    let file = tokio::fs::File::open(path).await?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).await?;
    if bytes.len() as u64 > limit {
        return Err(AppError::Other(
            "文件超过导入大小限制（TXT 32 MiB，阅读包 256 MiB）".into(),
        ));
    }
    state.books.prepare(&filename, bytes).await.map(Some)
}
#[tauri::command]
pub async fn commit_book_import(
    state: State<'_, AppState>,
    import_id: String,
    options: ImportOptions,
) -> Result<ImportedBook> {
    state.books.commit(&import_id, options).await
}
#[tauri::command]
pub async fn cancel_book_import(state: State<'_, AppState>, import_id: String) -> Result<()> {
    state.books.cancel(&import_id).await;
    Ok(())
}
#[tauri::command]
pub async fn set_book_word_mode(
    state: State<'_, AppState>,
    book_id: String,
    mode: WordMode,
) -> Result<()> {
    state.books.set_word_mode(&book_id, mode).await
}

/// Sentence-level translation writes from the reading page; returns the applied sentence ids.
#[tauri::command]
pub async fn apply_translations(
    state: State<'_, AppState>,
    book_id: String,
    chapter_file: String,
    items: Vec<TranslationWrite>,
) -> Result<Vec<String>> {
    state
        .books
        .apply_translations(&book_id, &chapter_file, &items)
        .await
}
