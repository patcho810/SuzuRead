//! AI 设置命令。前端只能得到“是否已有 Key”，永远拿不到 Key 明文。

use tauri::State;

use crate::{
    ai::{AiConnectionTestResult, AiSettingsInput, AiSettingsView},
    error::Result,
    state::AppState,
};

#[tauri::command]
pub async fn get_ai_settings(state: State<'_, AppState>) -> Result<AiSettingsView> {
    state.ai.get_settings(&state.pool).await
}

#[tauri::command]
pub async fn save_ai_settings(
    state: State<'_, AppState>,
    input: AiSettingsInput,
) -> Result<AiSettingsView> {
    state.ai.save_settings(&state.pool, input).await
}

#[tauri::command]
pub async fn test_ai_connection(
    state: State<'_, AppState>,
    input: AiSettingsInput,
) -> Result<AiConnectionTestResult> {
    state.ai.test_connection(input).await
}
