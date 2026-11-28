//! 书籍读取命令：打开 / 读章 / 删除。导入走 `commands::books`。

use srpkg_core::manifest::{Chapter, Manifest};
use tauri::State;

use crate::db::packages;
use crate::error::Result;
use crate::state::AppState;

/// 打开一本书：更新最近打开时间并返回其 manifest（含章节目录）。
#[tauri::command]
pub async fn open_package(state: State<'_, AppState>, library_id: String) -> Result<Manifest> {
    let manifest = state.books.manifest(&library_id).await?;
    packages::touch_last_opened(&state.pool, &library_id).await?;
    Ok(manifest)
}

#[tauri::command]
pub async fn load_chapter(
    state: State<'_, AppState>,
    library_id: String,
    chapter_file: String,
) -> Result<Chapter> {
    state.books.chapter(&library_id, &chapter_file).await
}

#[tauri::command]
pub async fn delete_package(state: State<'_, AppState>, library_id: String) -> Result<()> {
    state.books.delete(&library_id).await
}
