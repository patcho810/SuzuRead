//! 历史记录的唯一前端入口；不暴露路径、SQL 或凭据。
use crate::{
    db::history::{self, HistoryFilter, HistoryPage, NewHistory},
    error::Result,
    state::AppState,
};
use tauri::State;

#[tauri::command]
pub async fn record_query_history(state: State<'_, AppState>, input: NewHistory) -> Result<()> {
    history::insert(&state.pool, &input).await
}

#[tauri::command]
pub async fn list_query_history(
    state: State<'_, AppState>,
    filter: HistoryFilter,
) -> Result<HistoryPage> {
    history::list(&state.pool, &filter).await
}

#[tauri::command]
pub async fn delete_query_history(state: State<'_, AppState>, id: i64) -> Result<()> {
    history::delete(&state.pool, id).await
}
