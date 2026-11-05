//! 续读进度命令 —— 保存 / 读取「上次读到哪」。
//!
//! 前端在阅读时（防抖）调 `save_reading_progress` 记录当前章 + 块 + 滚动比例；
//! 打开书籍时调 `get_reading_progress` 拿回位置并滚回。数据全走 `db::progress`，
//! 命令层只做参数转发。

use tauri::State;

use crate::db::progress::{self, ReadingLocation, ReadingProgress};
use crate::error::Result;
use crate::state::AppState;

/// 保存某包的续读位置（每包一行，重复保存覆盖）。
#[tauri::command]
pub async fn save_reading_progress(
    state: State<'_, AppState>,
    library_id: String,
    chapter_id: String,
    block_id: Option<String>,
    scroll_ratio: f64,
    location: Option<ReadingLocation>,
) -> Result<()> {
    progress::save(
        &state.pool,
        &library_id,
        &chapter_id,
        block_id.as_deref(),
        scroll_ratio,
        location.as_ref(),
    )
    .await
}

/// 取某包的续读位置；从未保存过返回 `None`。
#[tauri::command]
pub async fn get_reading_progress(
    state: State<'_, AppState>,
    library_id: String,
) -> Result<Option<ReadingProgress>> {
    progress::get(&state.pool, &library_id).await
}
