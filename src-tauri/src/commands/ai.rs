//! AI 设置与对话命令。前端只能得到“是否已有 Key”，永远拿不到 Key 明文。

use tauri::{ipc::Channel, State};

use crate::{
    ai::{
        prompt::AiChatRequest,
        reading::{ReadingChatRequest, TurnView},
        AiConnectionTestResult, AiServiceInput, AiServiceView, ChatChunk,
    },
    db::ai_services::AiRoles,
    error::Result,
    state::AppState,
};

#[tauri::command]
pub async fn list_ai_services(state: State<'_, AppState>) -> Result<Vec<AiServiceView>> {
    state.ai.list_services(&state.pool).await
}

#[tauri::command]
pub async fn save_ai_service(
    state: State<'_, AppState>,
    input: AiServiceInput,
) -> Result<AiServiceView> {
    state.ai.save_service(&state.pool, input).await
}

#[tauri::command]
pub async fn delete_ai_service(state: State<'_, AppState>, service_id: String) -> Result<()> {
    state.ai.delete_service(&state.pool, &service_id).await
}

#[tauri::command]
pub async fn test_ai_service(
    state: State<'_, AppState>,
    input: AiServiceInput,
) -> Result<AiConnectionTestResult> {
    state.ai.test_service(&state.pool, input).await
}

#[tauri::command]
pub async fn get_ai_roles(state: State<'_, AppState>) -> Result<AiRoles> {
    state.ai.get_roles(&state.pool).await
}

#[tauri::command]
pub async fn save_ai_roles(state: State<'_, AppState>, roles: AiRoles) -> Result<AiRoles> {
    state.ai.save_roles(&state.pool, roles).await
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

/// 阅读页问答：先推送 `turn` 事件（这一轮的 id），其余同 `stream_ai_chat`。
#[tauri::command]
pub async fn stream_reading_chat(
    state: State<'_, AppState>,
    request: ReadingChatRequest,
    on_event: Channel<ChatChunk>,
) -> Result<Option<i64>> {
    Ok(state
        .ai
        .stream_reading_chat(&state.pool, &state.books, request, |chunk| {
            on_event.send(chunk).is_ok()
        })
        .await)
}

/// 重试会话里的一轮：复用同一行，按它提问时的章节和位置重新回答。
#[tauri::command]
pub async fn retry_reading_turn(
    state: State<'_, AppState>,
    book_id: String,
    turn_id: i64,
    request_id: String,
    on_event: Channel<ChatChunk>,
) -> Result<Option<i64>> {
    Ok(state
        .ai
        .retry_reading_turn(
            &state.pool,
            &state.books,
            &book_id,
            turn_id,
            &request_id,
            |chunk| on_event.send(chunk).is_ok(),
        )
        .await)
}

#[tauri::command]
pub async fn load_ai_session(state: State<'_, AppState>, book_id: String) -> Result<Vec<TurnView>> {
    state.ai.load_session(&state.pool, &book_id).await
}

#[tauri::command]
pub async fn clear_ai_session(state: State<'_, AppState>, book_id: String) -> Result<()> {
    state.ai.clear_session(&state.pool, &book_id).await
}
