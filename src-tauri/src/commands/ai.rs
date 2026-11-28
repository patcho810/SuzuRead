//! AI 设置与对话命令。前端只能得到“是否已有 Key”，永远拿不到 Key 明文。

use tauri::{ipc::Channel, State};

use crate::{
    ai::{
        prompt::AiChatRequest, AiConnectionTestResult, AiSettingsInput, AiSettingsView, ChatChunk,
    },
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

/// 流式对话：增量与结果都经 `on_event` 推送，命令本身在回答结束后才返回。
/// 失败同样以 `error` 事件送达，这里不返回 `Err`。
#[tauri::command]
pub async fn stream_ai_chat(
    state: State<'_, AppState>,
    request: AiChatRequest,
    on_event: Channel<ChatChunk>,
) -> Result<()> {
    state
        .ai
        .stream_chat(&state.pool, request, |chunk| on_event.send(chunk).is_ok())
        .await;
    Ok(())
}

#[tauri::command]
pub async fn cancel_ai_chat(state: State<'_, AppState>, request_id: String) -> Result<bool> {
    Ok(state.ai.cancel_chat(&request_id))
}

/// 一次性 AI 任务（译文基稿 / 结构判断）。事件协议与取消方式同 `stream_ai_chat`。
#[tauri::command]
pub async fn stream_ai_task(
    state: State<'_, AppState>,
    request: crate::ai::tasks::AiTaskRequest,
    on_event: Channel<ChatChunk>,
) -> Result<()> {
    state
        .ai
        .stream_task(&state.pool, request, |chunk| on_event.send(chunk).is_ok())
        .await;
    Ok(())
}
