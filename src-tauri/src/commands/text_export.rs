use crate::books::text_export::TextFormat;
use crate::error::{AppError, Result};
use crate::state::AppState;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn export_book_text(
    app: AppHandle,
    state: State<'_, AppState>,
    book_id: String,
    format: TextFormat,
    bilingual: bool,
) -> Result<bool> {
    let extension = match format {
        TextFormat::Txt => "txt",
        TextFormat::Markdown => "md",
    };
    let destination = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("文字导出", &[extension])
            .set_file_name(format!("书籍.{extension}"))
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
    let text = state.books.text_export(&book_id, format, bilingual).await?;
    super::project::atomic_write(&path, text.as_bytes()).await?;
    Ok(true)
}
